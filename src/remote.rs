//! El mando a distancia: otra invocación del programa le habla por un socket a la barra en
//! marcha. Con él funcionan los atajos de teclado (`linux-control-panel toggle spotlight`) y no
//! puede haber dos barras a la vez en la misma sesión.
//!
//! Quien manda una orden escribe una línea y se queda a la espera de la respuesta. Si se cansa y
//! se va, la barra no la cumple: quien la mandó ya la dio por perdida.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use linux_control_panel::domain::sound::Nudge;
use linux_control_panel::ui::shell::Panel;
use rustix::event::{PollFd, PollFlags, Timespec, poll};

#[cfg(test)]
mod tests;

/// Lo que espera quien manda una orden antes de dar a la barra por muda.
pub const PATIENCE: Duration = Duration::from_secs(2);
/// Lo que espera la barra a que quien llama diga su orden, o recoja la respuesta. Mucho menos
/// que [`PATIENCE`]: mientras se atiende a uno los demás hacen cola, y quien llama de verdad
/// escribe nada más conectar.
const HEARING: Duration = Duration::from_millis(250);
/// Lo más larga que puede ser una orden, en bytes.
const LONGEST: usize = 256;
/// Cada cuánto mira quien pidió «quit» si la barra ya soltó el socket.
const RELEASING: Duration = Duration::from_millis(10);
/// Cómo empieza la respuesta a una orden cumplida; detrás puede ir texto.
const DONE: &str = "ok";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Toggle(Panel),
    /// Un toque a las teclas del volumen.
    Volume(Nudge),
    Quit,
    /// Pregunta qué está enseñando la barra.
    State,
}

const PANELS: [(Panel, &str); 6] = [
    (Panel::ControlCenter, "control-center"),
    (Panel::Spotlight, "spotlight"),
    (Panel::SystemMenu, "system-menu"),
    (Panel::Workspaces, "workspaces"),
    (Panel::Notifications, "notifications"),
    (Panel::Monitor, "monitor"),
];

impl Order {
    fn encode(self) -> String {
        match self {
            Self::Quit => "quit".to_string(),
            Self::State => "state".to_string(),
            Self::Volume(nudge) => format!("volume {}", nudge.slug()),
            Self::Toggle(panel) => {
                let name = PANELS
                    .iter()
                    .find(|(known, _)| *known == panel)
                    .map_or("", |(_, name)| name);
                format!("toggle {name}")
            }
        }
    }

    fn decode(line: &str) -> Option<Self> {
        let mut words = line.split_whitespace();
        let order = match (words.next()?, words.next()) {
            ("quit", None) => Self::Quit,
            ("state", None) => Self::State,
            ("volume", Some(way)) => Self::Volume(Nudge::from_slug(way)?),
            ("toggle", Some(name)) => {
                Self::Toggle(PANELS.iter().find(|(_, known)| *known == name)?.0)
            }
            _ => return None,
        };
        words.next().is_none().then_some(order)
    }
}

/// El socket de esta sesión de Wayland. `None`: no hay carpeta de sesión donde ponerlo.
pub fn socket_path() -> Option<PathBuf> {
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    let display = std::env::var("WAYLAND_DISPLAY").unwrap_or_default();
    // `WAYLAND_DISPLAY` puede ser una ruta entera: basta su último tramo.
    let session = Path::new(&display)
        .file_name()
        .map_or_else(|| "wayland-0".into(), |name| name.to_string_lossy());
    Some(runtime.join(format!("linux-control-panel-{session}.sock")))
}

/// Se queda con el socket. `None`: ya lo atiende otra barra.
pub fn listen(path: &Path) -> io::Result<Option<UnixListener>> {
    // Mirar si el socket tiene dueño, borrar el que dejó una barra muerta y quedárselo son tres
    // pasos. Dos barras que arrancan a la vez los dan de una en una, con un cerrojo al lado del
    // socket: si no, las dos lo verían sin dueño y se quedarían las dos.
    let lock = File::options()
        .create(true)
        .append(true)
        .open(lock_path(path))?;
    lock.lock()?;
    claim(path)
}

/// El archivo con el que se turnan las barras que arrancan a la vez. Se queda donde está al
/// cerrar: borrarlo con otra barra esperándolo dejaría a cada una con un cerrojo distinto.
fn lock_path(socket: &Path) -> PathBuf {
    socket.with_extension("lock")
}

fn claim(path: &Path) -> io::Result<Option<UnixListener>> {
    match UnixListener::bind(path) {
        Ok(listener) => Ok(Some(listener)),
        Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
            if UnixStream::connect(path).is_ok() {
                return Ok(None);
            }
            // Lo dejó una barra que ya no existe.
            std::fs::remove_file(path)?;
            UnixListener::bind(path).map(Some)
        }
        Err(error) => Err(error),
    }
}

/// Atiende el socket en un hilo aparte: entrega cada orden que llega y contesta con lo que
/// devuelva `on_order`, que es el texto de la respuesta o por qué no se pudo cumplir.
pub fn serve(
    listener: UnixListener,
    on_order: impl Fn(Order) -> Result<String, String> + Send + 'static,
) -> io::Result<()> {
    thread::Builder::new()
        .name("mando".to_string())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                // Quien llama y se queda mudo, o se va sin esperar la respuesta, no detiene a los
                // demás: se pasa al siguiente.
                if let Err(error) = answer(stream, &on_order)
                    && error.kind() != io::ErrorKind::BrokenPipe
                {
                    eprintln!("linux-control-panel: mando a distancia: {error}");
                }
            }
        })
        .map(drop)
}

fn answer(
    stream: UnixStream,
    on_order: &impl Fn(Order) -> Result<String, String>,
) -> io::Result<()> {
    let Some(line) = heard(&stream)? else {
        // Solo miraba si había alguien, o no dijo nada a tiempo.
        return Ok(());
    };
    let done = match Order::decode(&line) {
        // Quien la mandó se cansó de esperar y ya ha hecho otra cosa: cumplirla ahora sería
        // abrirle un panel, o cerrarle la barra, cuando no lo espera.
        Some(_) if gone(&stream)? => return Ok(()),
        Some(order) => on_order(order),
        None => Err("no entiendo esa orden".to_string()),
    };
    // Quien no recoge la respuesta tampoco detiene a los demás.
    stream.set_write_timeout(Some(HEARING))?;
    // La respuesta va en una sola línea.
    match done {
        Ok(text) => writeln!(&stream, "{DONE} {}", text.replace('\n', " ")),
        Err(why) => writeln!(&stream, "{}", why.replace('\n', " ")),
    }
}

/// La línea que manda quien llama. `None`: no dijo nada en [`HEARING`], que cuenta desde que
/// se le atiende y no por cada trozo que mande. No se lee más de [`LONGEST`].
fn heard(mut stream: &UnixStream) -> io::Result<Option<String>> {
    let deadline = Instant::now() + HEARING;
    let mut line = Vec::new();
    let mut chunk = [0; LONGEST];
    while !line.contains(&b'\n') && line.len() < LONGEST {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(None);
        }
        stream.set_read_timeout(Some(left))?;
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => line.extend_from_slice(&chunk[..read]),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                return Ok(None);
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    let line = String::from_utf8_lossy(&line);
    let line = line.lines().next().unwrap_or_default().trim();
    Ok((!line.is_empty()).then(|| line.to_string()))
}

/// Si quien llamó ya cerró su punta. Quien solo deja de escribir y sigue esperando la respuesta
/// no se ha ido.
fn gone(stream: &UnixStream) -> io::Result<bool> {
    let mut asked = [PollFd::new(stream, PollFlags::empty())];
    let now = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    poll(&mut asked, Some(&now))?;
    Ok(asked[0].revents().contains(PollFlags::HUP))
}

/// Le da una orden a la barra en marcha y devuelve lo que contesta.
pub fn send(path: &Path, order: Order) -> io::Result<String> {
    let stream = UnixStream::connect(path)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    writeln!(&stream, "{}", order.encode())?;
    let mut reply = String::new();
    BufReader::new(&stream).read_line(&mut reply)?;
    let reply = reply.trim();
    let text = match reply.strip_prefix(DONE) {
        Some(text) => text.trim().to_string(),
        None if reply.is_empty() => return Err(io::Error::other("la barra no contestó")),
        None => return Err(io::Error::other(format!("la barra contestó: {reply}"))),
    };
    if order == Order::Quit {
        released(path);
    }
    Ok(text)
}

/// Espera a que la barra que dijo que sí a «quit» suelte el socket. Contesta en cuanto empieza a
/// cerrarse y aún tarda un momento en acabar: quien encadena «quit» con otro arranque no puede
/// encontrársela a medias, o la nueva la tomaría por una barra en marcha y se rendiría.
fn released(path: &Path) {
    let deadline = Instant::now() + PATIENCE;
    while Instant::now() < deadline && UnixStream::connect(path).is_ok() {
        thread::sleep(RELEASING);
    }
}
