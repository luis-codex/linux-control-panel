use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use gpui::{AppContext as _, TestAppContext};
use zbus::zvariant::{OwnedValue, Value};

use super::letter::Letter;
use super::*;
use crate::domain::notifications::{Action, Message, Timeout, Urgency};
use crate::domain::settings::Settings;
use crate::domain::theme::Appearance;
use crate::domain::wallpaper;
use crate::ui::shell::{Mode, Services, Shell, State};

/// Lo que se espera, como mucho, por algo que debe pasar enseguida.
const PATIENCE: Duration = Duration::from_secs(5);

fn hints(pairs: Vec<(&str, Value<'static>)>) -> HashMap<String, OwnedValue> {
    pairs
        .into_iter()
        .map(|(name, value)| {
            let owned = OwnedValue::try_from(value).expect("un valor sin descriptores");
            (name.to_string(), owned)
        })
        .collect()
}

fn letter(hints: &HashMap<String, OwnedValue>, timeout: i32) -> Letter {
    Letter::read(
        "Correo".to_string(),
        String::new(),
        "Asunto".to_string(),
        "Cuerpo".to_string(),
        Vec::new(),
        hints,
        timeout,
    )
}

#[test]
fn a_letter_reads_its_hints_whatever_their_type() {
    let read = letter(
        &hints(vec![
            ("urgency", Value::U8(2)),
            ("transient", Value::Bool(true)),
            ("image-path", Value::from("/tmp/foto.png")),
            ("desktop-entry", Value::from("org.example.Correo")),
            ("x-canonical-private-synchronous", Value::from("volumen")),
            ("category", Value::from("email.arrived")),
        ]),
        -1,
    );
    assert_eq!(read.urgency, Some(2));
    assert!(read.transient);
    assert_eq!(read.image.as_deref(), Some("/tmp/foto.png"));
    assert_eq!(read.desktop_entry.as_deref(), Some("org.example.Correo"));
    assert_eq!(read.tag.as_deref(), Some("volumen"));
    // Hay quien manda la urgencia como entero y lo pasajero como número.
    let loose = letter(
        &hints(vec![
            ("urgency", Value::I32(0)),
            ("transient", Value::U32(1)),
            ("image_path", Value::from("foto")),
            ("x-dunst-stack-tag", Value::from("brillo")),
        ]),
        -1,
    );
    assert_eq!(loose.urgency, Some(0));
    assert!(loose.transient);
    assert_eq!(loose.image.as_deref(), Some("foto"));
    assert_eq!(loose.tag.as_deref(), Some("brillo"));
    // Sin pistas, o con pistas que no son lo que dicen, se queda en lo normal.
    let odd = letter(
        &hints(vec![
            ("urgency", Value::from("alta")),
            ("transient", Value::I32(0)),
            ("image-path", Value::from("")),
        ]),
        -1,
    );
    assert_eq!(odd.urgency, None);
    assert!(!odd.transient);
    assert_eq!(odd.image, None);
    assert_eq!(letter(&HashMap::new(), -1), odd);
}

#[test]
fn a_letter_becomes_the_message_the_desktop_shows() {
    let find = |name: &str| (name != "no-existe").then(|| PathBuf::from(format!("/iconos/{name}")));
    let message = Letter {
        app_name: " Correo ".to_string(),
        app_icon: "mail-unread".to_string(),
        summary: "Asunto".to_string(),
        body: "Hola <b>Ana</b>,\nte escribo &amp; espero".to_string(),
        actions: ["default", "Abrir", "reply", "Responder", "suelta"]
            .map(str::to_string)
            .to_vec(),
        urgency: Some(2),
        transient: true,
        expire_timeout: 2500,
        ..Letter::default()
    }
    .message(find);
    let action = |key: &str, label: &str| Action {
        key: key.to_string(),
        label: label.to_string(),
    };
    assert_eq!(
        message,
        Message {
            app: "Correo".to_string(),
            summary: "Asunto".to_string(),
            body: "Hola Ana, te escribo & espero".to_string(),
            icon: Some(PathBuf::from("/iconos/mail-unread")),
            urgency: Urgency::Critical,
            timeout: Timeout::After(Duration::from_millis(2500)),
            transient: true,
            // Una clave sin su rótulo no es una acción.
            actions: vec![action("default", "Abrir"), action("reply", "Responder")],
        }
    );
}

#[test]
fn the_icon_is_the_image_of_the_notice_before_that_of_its_application() {
    let find = |name: &str| (name != "no-existe").then(|| PathBuf::from(name));
    let icon = |image: Option<&str>, app_icon: &str, entry: Option<&str>| {
        Letter {
            app_icon: app_icon.to_string(),
            image: image.map(str::to_string),
            desktop_entry: entry.map(str::to_string),
            ..Letter::default()
        }
        .message(find)
        .icon
    };
    let path = |text: &str| Some(PathBuf::from(text));
    assert_eq!(
        icon(Some("file:///tmp/foto.png"), "correo", None),
        path("/tmp/foto.png")
    );
    assert_eq!(
        icon(Some("no-existe"), "correo", Some("entrada")),
        path("correo")
    );
    assert_eq!(icon(None, "", Some("entrada")), path("entrada"));
    assert_eq!(icon(None, "no-existe", None), None);
    assert_eq!(icon(None, "", None), None);
}

#[test]
fn a_letter_says_how_long_and_how_urgent() {
    let read = |urgency: Option<u8>, timeout: i32| {
        let message = Letter {
            urgency,
            expire_timeout: timeout,
            ..Letter::default()
        }
        .message(|_| None);
        (message.urgency, message.timeout)
    };
    assert_eq!(read(None, -1), (Urgency::Normal, Timeout::Default));
    assert_eq!(read(Some(0), 0), (Urgency::Low, Timeout::Never));
    assert_eq!(read(Some(1), -7), (Urgency::Normal, Timeout::Default));
    assert_eq!(
        read(Some(9), 1),
        (Urgency::Normal, Timeout::After(Duration::from_millis(1)))
    );
}

#[test]
fn every_new_notice_gets_a_number_of_its_own() {
    let mut numbers = Numbers::default();
    assert_eq!(numbers.give(0, "Correo", None), 1);
    assert_eq!(numbers.give(0, "Correo", None), 2);
    // El que sustituye a otro se queda con su número.
    assert_eq!(numbers.give(1, "Correo", None), 1);
    // Un número de antes de arrancar no se le da luego a otro.
    assert_eq!(numbers.give(40, "Correo", None), 40);
    assert_eq!(numbers.give(0, "Correo", None), 41);
}

#[test]
fn notices_with_the_same_tag_share_a_number() {
    let mut numbers = Numbers::default();
    assert_eq!(numbers.give(0, "Sonido", Some("volumen")), 1);
    assert_eq!(numbers.give(0, "Sonido", Some("volumen")), 1);
    assert_eq!(numbers.give(0, "Sonido", Some("brillo")), 2);
    assert_eq!(
        numbers.give(0, "Pantalla", Some("volumen")),
        3,
        "la etiqueta es de cada aplicación"
    );
    // Si además dice a cuál sustituye, manda eso, y la etiqueta pasa a ese número.
    assert_eq!(numbers.give(2, "Sonido", Some("volumen")), 2);
    assert_eq!(numbers.give(0, "Sonido", Some("volumen")), 2);
    // Tras el último número no viene el cero, que significa «ninguno», ni el de un aviso que
    // sigue vivo: el 1, el 2 y el 3 lo están.
    numbers.last = u32::MAX;
    assert_eq!(numbers.give(0, "Correo", None), 4);
    // El de uno que ya se cerró, sí.
    numbers.forget(1);
    numbers.last = u32::MAX;
    assert_eq!(numbers.give(0, "Correo", None), 1);
    // Y la etiqueta de un aviso cerrado deja de llevar a su número.
    numbers.forget(3);
    numbers.last = 10;
    assert_eq!(numbers.give(0, "Pantalla", Some("volumen")), 11);
}

#[test]
fn without_a_bus_there_is_nothing_to_tell() {
    let service = DbusNotifications::with_icons(None, Vec::new(), None);
    assert!(service.take().is_empty());
    assert_eq!(service.closed(1, Reason::Dismissed), Ok(()));
    assert_eq!(service.invoked(1, "default"), Ok(()));
}

/// Un bus de D-Bus aparte, solo para la prueba: nada de la sesión lo conoce.
struct PrivateBus {
    daemon: Child,
    folder: PathBuf,
    address: String,
}

impl PrivateBus {
    /// `None`: en este equipo no está `dbus-daemon`.
    fn start(name: &str) -> Option<Self> {
        let folder = std::env::temp_dir().join(format!("lcp-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("una carpeta temporal");
        let socket = format!("unix:path={}", folder.join("bus").display());
        let mut daemon = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address"])
            .arg(format!("--address={socket}"))
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut address = String::new();
        let out = daemon.stdout.take().expect("la salida del bus");
        BufReader::new(out)
            .read_line(&mut address)
            .expect("la dirección del bus");
        Some(Self {
            daemon,
            folder,
            address: address.trim().to_string(),
        })
    }

    fn tool(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .env("DBUS_SESSION_BUS_ADDRESS", &self.address)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    /// Llama a un método del servicio con `busctl` y devuelve lo que contesta.
    fn call(&self, method: &str, arguments: &[&str]) -> String {
        let output = self
            .tool("busctl")
            .arg(format!("--address={}", self.address))
            .args(["call", NAME, PATH, NAME, method])
            .args(arguments)
            .output()
            .expect("busctl");
        said(&output)
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        // Si ya acabó por su cuenta no hay nada que matar ni que esperar.
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn said(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
    .trim()
    .to_string()
}

fn has(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|folder| Path::new(&folder).join(program).is_file())
    })
}

/// Espera a que `ready` dé algo.
fn wait_for<T>(what: &str, mut ready: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(value) = ready() {
            return value;
        }
        assert!(start.elapsed() < PATIENCE, "no llegó: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Espera a que acabe un programa y devuelve lo que escribió.
fn finish(mut child: Child, what: &str) -> String {
    wait_for(what, || child.try_wait().expect("el estado del programa"));
    let mut text = String::new();
    if let Some(mut out) = child.stdout.take() {
        out.read_to_string(&mut text)
            .expect("la salida del programa");
    }
    text.trim().to_string()
}

#[test]
fn applications_reach_the_service_on_a_private_bus_and_hear_back() {
    if !["dbus-daemon", "notify-send", "busctl"]
        .into_iter()
        .all(has)
    {
        eprintln!("faltan dbus-daemon, notify-send o busctl: no se prueba el bus");
        return;
    }
    let bus = PrivateBus::start("avisos").expect("el bus de la prueba");
    let service = DbusNotifications::with_icons(Some(bus.address.clone()), Vec::new(), None);
    let heard = Arc::new(AtomicU32::new(0));
    let counter = heard.clone();
    let watch = service
        .watch(Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }))
        .expect("el nombre del servicio, que nadie tiene");
    let mut events = Vec::new();
    let mut next = |what: &str| {
        wait_for(what, || {
            events.extend(service.take());
            (!events.is_empty()).then(|| events.remove(0))
        })
    };
    // El siguiente aviso. Por el camino puede venir la retirada del anterior: hay programas que
    // cierran su aviso al acabar.
    let mut posted = |what: &str| loop {
        if let Event::Posted { id, message } = next(what) {
            return (id, message);
        }
    };

    // Otro que quiera atender los avisos en el mismo bus no puede.
    let second = DbusNotifications::with_icons(Some(bus.address.clone()), Vec::new(), None);
    let refused = second
        .watch(Arc::new(|| ()))
        .err()
        .expect("el nombre ya tiene dueño");
    assert!(refused.to_string().contains("otro programa"), "{refused}");

    assert_eq!(
        bus.call("GetCapabilities", &[]),
        "as 4 \"actions\" \"body\" \"icon-static\" \"persistence\""
    );
    assert_eq!(
        bus.call("GetServerInformation", &[]),
        format!(
            "ssss \"linux-control-panel\" \"linux-control-panel\" \"{}\" \"1.2\"",
            env!("CARGO_PKG_VERSION")
        )
    );

    // Un aviso de los de verdad, con `notify-send`: imprime el número que le dan.
    let sent = bus
        .tool("notify-send")
        .args(["--print-id", "--app-name=Correo", "--urgency=critical"])
        .args(["--expire-time=3000", "--transient"])
        .args(["Asunto", "Hola <b>Ana</b> &amp; compañía"])
        .output()
        .expect("notify-send");
    assert_eq!(said(&sent), "1");
    let (id, message) = posted("el aviso");
    assert_eq!(id, 1);
    assert_eq!(message.app, "Correo");
    assert_eq!(message.summary, "Asunto");
    assert_eq!(message.body, "Hola Ana & compañía");
    assert_eq!(message.urgency, Urgency::Critical);
    assert_eq!(message.timeout, Timeout::After(Duration::from_secs(3)));
    assert!(message.transient);
    assert!(
        heard.load(Ordering::SeqCst) >= 1,
        "se avisó de que llegó algo"
    );

    // La aplicación lo retira: llega aquí y a ella se le dice que se cerró.
    assert_eq!(bus.call("CloseNotification", &["u", "1"]), "");
    let mut withdrawn = None;
    wait_for("la retirada", || {
        withdrawn = service.take().into_iter().next();
        withdrawn.clone()
    });
    assert_eq!(withdrawn, Some(Event::Withdrawn(1)));

    // Uno con una acción: `notify-send` espera y escribe la que elija el usuario.
    let waiting = bus
        .tool("notify-send")
        .args(["--action=default=Abrir", "Con acción"])
        .spawn()
        .expect("notify-send");
    let (id, message) = posted("el aviso con acción");
    assert_eq!(id, 2);
    assert_eq!(
        message.actions,
        [Action {
            key: "default".to_string(),
            label: "Abrir".to_string()
        }]
    );
    assert_eq!(service.invoked(2, "default"), Ok(()));
    assert_eq!(
        finish(waiting, "que notify-send oyera la acción"),
        "default"
    );

    // Uno que espera a que lo cierren.
    let waiting = bus
        .tool("notify-send")
        .args(["--wait", "Hasta que lo quiten"])
        .spawn()
        .expect("notify-send");
    let (id, _) = posted("el aviso que espera");
    assert_eq!(id, 3);
    assert_eq!(service.closed(3, Reason::Dismissed), Ok(()));
    finish(waiting, "que notify-send oyera el cierre");

    // Al dejar de atender se suelta el nombre: otro puede cogerlo.
    drop(watch);
    let third = DbusNotifications::with_icons(Some(bus.address.clone()), Vec::new(), None);
    let taken = wait_for("que el nombre quedara libre", || {
        third.watch(Arc::new(|| ())).ok()
    });
    drop(taken);
}

/// Un servicio sin bus y quien atendería en él a las aplicaciones: lo que llega por `Notify` se
/// recoge luego con `take`, como en la barra.
fn served() -> (DbusNotifications, Daemon) {
    let service = DbusNotifications::with_icons(None, Vec::new(), None);
    let daemon = Daemon {
        shared: service.shared.clone(),
    };
    (service, daemon)
}

/// Una aplicación llama a `Notify`. Devuelve el número que le dan.
fn notify(daemon: &Daemon, app: &str, replaces: u32, summary: &str, body: &str) -> u32 {
    zbus::block_on(daemon.notify(
        app.to_string(),
        replaces,
        String::new(),
        summary.to_string(),
        body.to_string(),
        Vec::new(),
        HashMap::new(),
        -1,
    ))
}

/// Lo que el servicio entrega de los avisos que le han llegado.
fn taken(service: &DbusNotifications) -> Vec<(u32, Message)> {
    let posted = |event| match event {
        Event::Posted { id, message } => Some((id, message)),
        Event::Withdrawn(_) => None,
    };
    service.take().into_iter().filter_map(posted).collect()
}

/// Lo que el centro acaba enseñando de un aviso que una aplicación manda por `Notify`, por el
/// mismo camino que en la barra: lo recoge el servicio y lo lee el escritorio.
fn kept_in_the_center(summary: &str, body: &str) -> Message {
    let (service, daemon) = served();
    let id = notify(&daemon, "Correo", 0, summary, body);
    let mut services = Services::demo(
        Arc::new(wallpaper::generated(64, 36)),
        Settings::default(),
        Appearance::Dark,
    );
    services.notifications = Arc::new(service);
    let (state, _) = State::read(&services);
    let kept = state.center.find(id).expect("el aviso, en el centro");
    kept.message.clone()
}

/// El servicio no anuncia `body-markup`: las aplicaciones que lo miran le mandan el texto tal
/// cual. Las marcas de la especificación (`<b>`, `<i>`, `<u>`, `<a>`, `<img>`) se quitan; una
/// dirección de correo, el nombre de una tecla o un tipo de código no lo son.
#[test]
fn text_between_angles_that_is_not_markup_is_kept() {
    let message = kept_in_the_center(
        "Correo de Ana <ana@example.com>",
        "Pulsa <Intro> para ver <b>ya</b> el Vec<String>",
    );
    assert_eq!(message.summary, "Correo de Ana <ana@example.com>");
    assert_eq!(message.body, "Pulsa <Intro> para ver ya el Vec<String>");
}

/// El adaptador ya entrega el aviso limpio y el escritorio vuelve a limpiar lo que recibe: lo que
/// una aplicación escribió con entidades para que se viera tal cual no puede perderse en la
/// segunda pasada. Aquí, con lo que ya esperaba al arrancar la barra.
#[test]
fn a_notice_is_tidied_only_once_on_its_way_to_the_center() {
    let message = kept_in_the_center("Ana", "<b>Ana</b>: mira &lt;esto&gt; y AT&amp;amp;T");
    assert_eq!(message.body, "Ana: mira <esto> y AT&amp;T");
}

/// Lo mismo con la barra ya en marcha: el aviso asoma bajo ella.
#[gpui::test]
fn a_notice_is_tidied_only_once_on_its_way_to_the_banner(cx: &mut TestAppContext) {
    // Una dirección en la que no hay ningún bus: la barra no atiende a nadie, pero se entera de
    // lo que llega al servicio.
    let service = DbusNotifications::with_icons(
        Some("unix:path=/no/existe/este/bus".to_string()),
        Vec::new(),
        None,
    );
    let daemon = Daemon {
        shared: service.shared.clone(),
    };
    let mut services = Services::demo(
        Arc::new(wallpaper::generated(64, 36)),
        Settings::default(),
        Appearance::Dark,
    );
    services.notifications = Arc::new(service);
    let (state, _) = State::read(&services);
    let shell = cx.new(|cx| Shell::new(services, state, Mode::Desktop, cx));
    cx.run_until_parked();
    let id = notify(
        &daemon,
        "Chat",
        0,
        "Ana",
        "<b>Ana</b>: mira &lt;esto&gt; y AT&amp;amp;T",
    );
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    let shown = shell.read_with(cx, |shell, _| {
        let banner = shell.center().banners().iter().find(|b| b.id == id);
        banner.map(|banner| banner.message.body.clone())
    });
    assert_eq!(shown.as_deref(), Some("Ana: mira <esto> y AT&amp;T"));
}

/// Un aviso nuevo no puede llevarse el número de otro que sigue a la vista: lo sustituiría, y las
/// señales de cierre y de acción de uno le llegarían a la aplicación del otro.
#[test]
fn a_new_notice_never_gets_the_number_of_one_still_alive() {
    let (service, daemon) = served();
    assert_eq!(notify(&daemon, "Correo", 0, "uno", ""), 1);
    assert_eq!(notify(&daemon, "Chat", 0, "dos", ""), 2);
    // Un cliente dice sustituir al último número posible.
    assert_eq!(notify(&daemon, "Raro", u32::MAX, "tres", ""), u32::MAX);
    let fresh = notify(&daemon, "Agenda", 0, "cuatro", "");
    let alive: Vec<u32> = taken(&service).into_iter().map(|(id, _)| id).collect();
    assert_eq!(alive, [1, 2, u32::MAX, fresh]);
    assert!(
        fresh != 0 && ![1, 2, u32::MAX].contains(&fresh),
        "al aviso nuevo le tocó el {fresh}, que ya es de otro"
    );
}

/// Limpiar el texto de un aviso tiene que costar en proporción a su tamaño: aquí, un cuarto de
/// mebibyte de «<» sin cerrar, que cualquier programa de la sesión puede mandar.
#[test]
fn tidying_a_huge_notice_takes_time_in_proportion_to_its_size() {
    const BODY: usize = 256 * 1024;
    // Texto corriente de ese tamaño se limpia en uno o dos milisegundos.
    const ENOUGH: Duration = Duration::from_millis(200);
    let letter = Letter {
        summary: "Enorme".to_string(),
        body: "<".repeat(BODY),
        ..Letter::default()
    };
    let started = Instant::now();
    let message = letter.message(|_| None);
    let took = started.elapsed();
    assert!(message.body.starts_with('<'), "un «<» suelto es texto");
    assert!(took < ENOUGH, "limpiar {} KiB tardó {took:?}", BODY / 1024);
}
