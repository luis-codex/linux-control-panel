//! Programas del sistema: lanzarlos, leer lo que contestan y seguir lo que van diciendo.

use std::fs::File;
use std::io::{self, ErrorKind, Read, Write};
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;

use crate::domain::shared::service::{ServiceError, Watch};
use crate::infra::shared::lines;

#[cfg(test)]
mod tests;

/// Lo más que se espera a un programa del que solo se quiere la respuesta. Uno que no contesta
/// (`bluetoothctl` sin su servicio se queda esperándolo para siempre) no puede dejar parada la
/// barra: pasado el plazo se le mata y cuenta como un fallo más.
pub const PROMPT: Duration = Duration::from_secs(4);
/// Lo más que se deja pasar entre dos miradas a un programa que ya cerró lo que escribía y aún
/// no ha salido.
const EXITING: Duration = Duration::from_millis(5);
/// Espera antes de relanzar un programa de vigilancia que se cerró solo.
const RESTART_AFTER: Duration = Duration::from_secs(2);
/// La configuración regional en la que se lanza a los programas de vigilancia: lo que escriben
/// se lee con código, y en ella lo escriben igual sea cual sea el idioma de la sesión.
const PLAIN_LOCALE: (&str, &str) = ("LC_ALL", "C");
/// De util-linux. Con él, el núcleo mata al programa vigilante si este proceso muere sin poder
/// pararlo (por ejemplo con `kill`): sin eso se quedaría huérfano.
const LEASH: &str = "setpriv";
const LEASH_ARGS: [&str; 3] = ["--pdeathsig", "TERM", "--"];

fn command_line(program: &str, args: &[&str]) -> String {
    [&[program], args].concat().join(" ")
}

fn failed(program: &str, args: &[&str], detail: impl Into<String>) -> ServiceError {
    ServiceError::Failed {
        command: command_line(program, args),
        detail: detail.into(),
    }
}

fn not_started(program: &str, args: &[&str], error: &io::Error) -> ServiceError {
    if error.kind() == ErrorKind::NotFound {
        ServiceError::Missing(program.to_string())
    } else {
        failed(program, args, error.to_string())
    }
}

/// Un candado envenenado solo dice que otro hilo falló con él cogido: el dato sigue ahí.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Lanza `program`, espera a que acabe y devuelve lo que escribió. No se le espera más de
/// [`PROMPT`].
pub fn output(program: &str, args: &[&str]) -> Result<Vec<u8>, ServiceError> {
    answered(program, args, Some(PROMPT))
}

/// Como [`run`], esperando lo que haga falta: para los programas que esperan a una persona
/// (marcar una zona de la pantalla, escribir una contraseña) o a otro aparato (unirse a una red).
pub fn patient(program: &str, args: &[&str]) -> Result<String, ServiceError> {
    Ok(String::from_utf8_lossy(&answered(program, args, None)?).into_owned())
}

/// Lanza `program` con un tubo para lo que escriba y otro para sus errores.
fn piped(program: &str, args: &[&str]) -> Result<Child, ServiceError> {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| not_started(program, args, &error))
}

fn answered(
    program: &str,
    args: &[&str],
    limit: Option<Duration>,
) -> Result<Vec<u8>, ServiceError> {
    let output = finished(piped(program, args)?, limit, program, args)?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    Err(refusal(program, args, &output))
}

/// Lo que `program` contestó, saliera como saliera: lo que escribió y con qué código. Para los
/// programas que dicen algo con ese código. No se le espera más de `limit`.
pub fn outcome(program: &str, args: &[&str], limit: Duration) -> Result<Output, ServiceError> {
    finished(piped(program, args)?, Some(limit), program, args)
}

/// El fallo de un programa que salió mal: lo que dijo al salir o, si calló, con qué código.
pub fn refusal(program: &str, args: &[&str], output: &Output) -> ServiceError {
    let said = if output.stderr.is_empty() {
        &output.stdout
    } else {
        &output.stderr
    };
    let said = String::from_utf8_lossy(said);
    let detail = match said.trim() {
        "" => output.status.to_string(),
        said => said.to_string(),
    };
    failed(program, args, detail)
}

/// Lanza `program` sin escuchar lo que escriba y espera, no más de `limit`, a que acabe bien.
/// Para el que deja otro programa en marcha: ese heredaría los tubos y, con ellos abiertos,
/// parecería que el primero no ha acabado.
pub fn settled(program: &str, args: &[&str], limit: Duration) -> Result<(), ServiceError> {
    let child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| not_started(program, args, &error))?;
    let status = finished(child, Some(limit), program, args)?.status;
    if status.success() {
        Ok(())
    } else {
        Err(failed(program, args, status.to_string()))
    }
}

/// Como [`output`], en texto.
pub fn run(program: &str, args: &[&str]) -> Result<String, ServiceError> {
    Ok(String::from_utf8_lossy(&output(program, args)?).into_owned())
}

/// Lo que `program` escribió, acabe como acabe. Hay programas, como `df`, que dicen que fallaron
/// con que una sola de las cosas que miran no se deje, y lo demás que escribieron vale.
pub fn said(program: &str, args: &[&str]) -> Result<String, ServiceError> {
    let child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| not_started(program, args, &error))?;
    let output = finished(child, Some(PROMPT), program, args)?;
    if output.stdout.is_empty() && !output.status.success() {
        return Err(failed(program, args, output.status.to_string()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Espera a que `child` acabe y devuelve lo que escribió. Con `limit`, no más que eso.
fn finished(
    child: Child,
    limit: Option<Duration>,
    program: &str,
    args: &[&str],
) -> Result<Output, ServiceError> {
    let waited = match limit {
        None => child.wait_with_output().map(Some),
        Some(limit) => within(child, Instant::now() + limit),
    };
    match waited {
        Ok(Some(output)) => Ok(output),
        Ok(None) => {
            let limit = limit.unwrap_or_default();
            Err(failed(program, args, format!("no contestó en {limit:?}")))
        }
        Err(error) => Err(failed(program, args, error.to_string())),
    }
}

/// Lo que queda hasta `deadline`. `None`: ya pasó.
fn left(deadline: Instant) -> Option<Duration> {
    Some(deadline.saturating_duration_since(Instant::now())).filter(|left| !left.is_zero())
}

/// Espera a `child` hasta `deadline`, recogiendo lo que escribe. `None`: no acabó a tiempo, y
/// se le mató.
fn within(mut child: Child, deadline: Instant) -> io::Result<Option<Output>> {
    // Sus dos tubos, como archivos: la salida y los errores.
    let mut pipes = [
        child.stdout.take().map(OwnedFd::from).map(File::from),
        child.stderr.take().map(OwnedFd::from).map(File::from),
    ];
    let mut written = [Vec::new(), Vec::new()];
    let mut chunk = [0; 8192];
    // Un programa cierra sus tubos al acabar: mientras quede uno abierto, sigue en marcha.
    while pipes.iter().any(Option::is_some) {
        let Some(left) = left(deadline) else {
            return given_up(child, written);
        };
        let left = Timespec::try_from(left).map_err(io::Error::other)?;
        let open = (0..pipes.len()).filter(|index| pipes[*index].is_some());
        let ready: Vec<usize> = {
            let mut asked: Vec<PollFd<'_>> = pipes
                .iter()
                .flatten()
                .map(|pipe| PollFd::new(pipe, PollFlags::IN))
                .collect();
            match poll(&mut asked, Some(&left)) {
                Ok(_) => {}
                // Una señal cortó la espera: la vuelta siguiente decide.
                Err(Errno::INTR) => continue,
                Err(error) => return Err(error.into()),
            }
            open.zip(&asked)
                .filter(|(_, pipe)| !pipe.revents().is_empty())
                .map(|(index, _)| index)
                .collect()
        };
        for index in ready {
            let Some(pipe) = pipes[index].as_mut() else {
                continue;
            };
            match pipe.read(&mut chunk) {
                Ok(0) => pipes[index] = None,
                Ok(read) => written[index].extend_from_slice(&chunk[..read]),
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
    }
    // Ya no escribe: le queda salir, que es cosa de un instante.
    let mut pause = Duration::from_micros(50);
    loop {
        if left(deadline).is_none() || child.try_wait()?.is_some() {
            return given_up(child, written);
        }
        thread::sleep(pause);
        pause = (pause * 2).min(EXITING);
    }
}

/// Deja de esperar a `child`. Si ya salió, se da lo que escribió; si no, se le mata.
fn given_up(mut child: Child, written: [Vec<u8>; 2]) -> io::Result<Option<Output>> {
    if let Some(status) = child.try_wait()? {
        let [stdout, stderr] = written;
        return Ok(Some(Output {
            status,
            stdout,
            stderr,
        }));
    }
    // Puede haber salido justo ahora: entonces no hay a quién matar, y recogerlo basta.
    let _ = child.kill();
    child.wait()?;
    Ok(None)
}

/// Lanza `program` dándole `input` por la entrada estándar.
pub fn feed(program: &str, args: &[&str], input: &Path) -> Result<(), ServiceError> {
    let file = File::open(input).map_err(|error| failed(program, args, error.to_string()))?;
    let status = Command::new(program)
        .args(args)
        .stdin(file)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| not_started(program, args, &error))?;
    if status.success() {
        Ok(())
    } else {
        Err(failed(program, args, status.to_string()))
    }
}

/// Lanza `program`, le da `input` por la entrada estándar y devuelve lo que escribió.
pub fn ask(program: &str, args: &[&str], input: &str) -> Result<String, ServiceError> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| not_started(program, args, &error))?;
    if let Some(mut stdin) = child.stdin.take() {
        // Si el programa ya no escucha, lo dirá al salir: es eso lo que se devuelve.
        let _ = stdin.write_all(input.as_bytes());
    }
    let output = child
        .wait_with_output()
        .map_err(|error| failed(program, args, error.to_string()))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(failed(program, args, output.status.to_string()))
    }
}

/// Dónde está `program`: en `PATH`, o él mismo si ya es una ruta.
pub fn find_program(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        return Path::new(program).is_file().then(|| PathBuf::from(program));
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|folder| folder.join(program))
        .find(|candidate| candidate.is_file())
}

/// Lanza `program` y entrega cada línea que escribe, hasta que se suelte la vigilancia.
///
/// Si el programa se cierra solo se le relanza, y se entrega una línea vacía: mientras no estuvo
/// pudo perderse algún cambio.
///
/// Se le lanza en la configuración regional «C», para que escriba lo mismo esté la sesión en el
/// idioma que esté: `pactl subscribe` traduce sus avisos. En ella un programa puede cambiar las
/// letras que no son ASCII: lo que se sigue así sirve de aviso, no para leer nombres.
pub fn follow(
    program: &str,
    args: &[&str],
    mut on_line: impl FnMut(&str) + Send + 'static,
) -> Result<Watch, ServiceError> {
    if find_program(program).is_none() {
        return Err(ServiceError::Missing(program.to_string()));
    }
    let start = {
        let mut words: Vec<String> = Vec::new();
        if find_program(LEASH).is_some() {
            words.push(LEASH.to_string());
            words.extend(LEASH_ARGS.map(str::to_string));
        }
        words.push(program.to_string());
        words.extend(args.iter().map(|arg| arg.to_string()));
        move || {
            Command::new(&words[0])
                .args(&words[1..])
                .env(PLAIN_LOCALE.0, PLAIN_LOCALE.1)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
        }
    };
    let first = start().map_err(|error| not_started(program, args, &error))?;
    let stopped = Arc::new(AtomicBool::new(false));
    let running: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(None));
    let (thread_stopped, thread_running) = (stopped.clone(), running.clone());
    thread::Builder::new()
        .name(format!("sigue-{program}"))
        .spawn(move || {
            let (stopped, running) = (thread_stopped, thread_running);
            let mut next = Some(first);
            while let Some(mut child) = next.take() {
                let written = child.stdout.take();
                *locked(&running) = Some(child);
                // Pudo pararse mientras arrancaba: entonces nadie lo ha matado todavía.
                if stopped.load(Ordering::SeqCst)
                    && let Some(child) = locked(&running).as_mut()
                {
                    let _ = child.kill();
                }
                for line in written.into_iter().flat_map(lines::of) {
                    on_line(&line);
                }
                if let Some(mut child) = locked(&running).take() {
                    let _ = child.wait();
                }
                if stopped.load(Ordering::SeqCst) {
                    break;
                }
                thread::sleep(RESTART_AFTER);
                if stopped.load(Ordering::SeqCst) {
                    break;
                }
                next = start().ok();
                on_line("");
            }
        })
        .map_err(|error| failed(program, args, error.to_string()))?;
    Ok(Watch::new(move || {
        stopped.store(true, Ordering::SeqCst);
        if let Some(child) = locked(&running).as_mut() {
            let _ = child.kill();
        }
    }))
}
