//! Los datos de la pantalla de demostración y de las capturas.

use crate::domain::audio::{AudioDevice, AudioKind, Routes};
use crate::domain::clock::Moment;
use crate::domain::devices::{Device, DeviceKind};
use crate::domain::launcher::AppEntry;
use crate::domain::layout::Rect;
use crate::domain::media::NowPlaying;
use crate::domain::networks::Network;
use crate::domain::notifications::{Action, DEFAULT_ACTION, Message, Urgency};
use crate::domain::radio::Radio;
use crate::domain::sound::{Level, Sound};
use crate::domain::system::System;
use crate::domain::vitals::{Cpu, Disk, Gpu, History, KEPT, Memory, Trail, Vitals};
use crate::domain::voice::Voice;
use crate::domain::workspaces::{WindowBox, Workspace, Workspaces};

/// Clase de la ventana en primer plano: la del gestor de archivos de [`apps`].
pub const ACTIVE_WINDOW: &str = "org.gnome.Nautilus";
/// Lo que hay escrito en el buscador.
pub const QUERY: &str = "pan";

/// Un sistema cualquiera: sin logotipo propio, la barra enseña un icono neutro.
pub fn system() -> System {
    System {
        name: "Linux".to_string(),
        kernel: Some("6.12.0".to_string()),
        logo: None,
    }
}

/// Un equipo cualquiera a media tarde: ocho núcleos, con sus dieciséis hilos casi parados, la
/// memoria algo más que mediada, una gráfica sin trabajo y dos discos de estado sólido.
pub fn vitals() -> Vitals {
    const GB: u64 = 1024 * 1024 * 1024;
    let disk = |mount: &str, total: u64, used: u64, free: u64| Disk {
        mount: mount.to_string(),
        total: total * GB,
        used: used * GB,
        free: free * GB,
        solid: Some(true),
    };
    Vitals {
        cpu: Some(Cpu {
            busy: 0.12,
            cores: vec![
                0.31, 0.08, 0.14, 0.05, 0.22, 0.03, 0.09, 0.04, 0.27, 0.06, 0.11, 0.02, 0.18, 0.07,
                0.19, 0.06,
            ],
            model: "Ryzen 7 5700X".to_string(),
            physical: Some(8),
            temperature: Some(54.0),
        }),
        memory: Some(Memory {
            total: 16 * GB,
            used: 10 * GB,
            swap_total: 8 * GB,
            swap_used: 3 * GB / 2,
        }),
        gpu: Some(Gpu {
            name: "GeForce RTX 4060".to_string(),
            busy: 0.08,
            memory: Some((3 * GB / 2, 8 * GB)),
            temperature: Some(46.0),
        }),
        disks: vec![disk("/home", 500, 238, 238), disk("/", 100, 45, 50)],
    }
}

/// Lo que ese equipo dijo en los dos minutos de antes: el procesador con dos ratos de trabajo, la
/// memoria llenándose un poco y la gráfica con algo que hacer a ratos. Acaba en lo que dice ahora
/// [`vitals`].
pub fn history() -> History {
    // Un rato de trabajo: sube y baja alrededor de la lectura `centre`, a lo largo de `wide`.
    let bump = |index: usize, centre: f32, wide: f32, high: f32| {
        let away = (index as f32 - centre) / wide;
        high * (-away * away).exp()
    };
    // Lo que nunca está quieto del todo.
    let ripple = |index: usize, pace: f32| 0.012 * (index as f32 * pace).sin();
    let last = KEPT - 1;
    // La última lectura es la de ahora, tal cual: es lo que dice la barra.
    let ending = |index: usize, now: f32, before: f32| if index == last { now } else { before };
    let cpu = (0..KEPT).map(|index| {
        let work = bump(index, 19.0, 3.5, 0.48) + bump(index, 43.0, 4.5, 0.25);
        ending(index, 0.12, 0.11 + work + ripple(index, 1.7))
    });
    let memory = (0..KEPT).map(|index| {
        let filling = 0.058 / (1.0 + (-(index as f32 - 27.0) / 3.0).exp());
        ending(index, 0.625, 0.567 + filling)
    });
    let gpu = (0..KEPT).map(|index| {
        let work = bump(index, 20.0, 2.0, 0.12) + bump(index, 34.0, 4.5, 0.30);
        let waking = bump(index, last as f32, 1.5, 0.034);
        ending(
            index,
            0.08,
            0.046 + work + waking + 0.5 * ripple(index, 2.3),
        )
    });
    History {
        cpu: Trail::of(cpu),
        memory: Trail::of(memory),
        gpu: Trail::of(gpu),
    }
}

/// Hex en marcha y sin nada entre manos: sus dos controles dicen «Listo».
pub fn voice() -> Voice {
    Voice::IDLE
}

pub fn sound() -> Sound {
    Sound {
        level: Level::new(0.45),
        muted: false,
    }
}

pub fn wifi() -> Radio {
    Radio::On {
        link: Some("Casa_5G".to_string()),
    }
}

/// Las redes al alcance: la de [`wifi`], otra que el sistema ya conoce y tres nuevas.
pub fn networks() -> Vec<Network> {
    let network = |ssid: &str, signal: u8, secured: bool, known: bool| Network {
        ssid: ssid.to_string(),
        signal,
        secured,
        known,
        connected: false,
    };
    vec![
        network("Casa_5G", 82, true, true),
        network("Oficina", 64, true, true),
        network("Invitados", 48, false, false),
        network("Vecinos_2G", 37, true, false),
        network("Cafetería", 22, false, false),
    ]
}

/// Los avisos que ya esperan en el centro, del más viejo al más nuevo: uno sin cuerpo y con
/// botones, uno corto y uno largo que se puede abrir.
/// La aplicación de la que hay varios avisos: su grupo es el que se despliega en las capturas.
pub const GROUPED: &str = "Mensajes";

pub fn notices() -> Vec<Message> {
    let action = |key: &str, label: &str| Action {
        key: key.to_string(),
        label: label.to_string(),
    };
    let message = |app: &str, summary: &str, body: &str, actions: Vec<Action>| Message {
        app: app.to_string(),
        summary: summary.to_string(),
        body: body.to_string(),
        actions,
        ..Message::default()
    };
    // Del más viejo al más nuevo. Tres son de la misma aplicación: en el centro van juntos.
    vec![
        message(
            "Mensajes",
            "Carlos",
            "Te paso el informe esta tarde.",
            Vec::new(),
        ),
        message(
            "Actualizaciones",
            "Hay 12 actualizaciones",
            "",
            vec![action("install", "Instalar"), action("later", "Más tarde")],
        ),
        message(
            "Mensajes",
            "Marta",
            "Ya está subido el documento.",
            Vec::new(),
        ),
        message(
            "Calendario",
            "Reunión de equipo",
            "En 10 minutos · Sala 2",
            Vec::new(),
        ),
        message(
            "Mensajes",
            "Ana",
            "¿Comemos juntos mañana? Conozco un sitio nuevo cerca de la oficina.",
            vec![action(DEFAULT_ACTION, "Abrir")],
        ),
    ]
}

/// Los avisos que llegan con todo ya en marcha, por orden: uno que se puede abrir y uno urgente,
/// que no se va solo.
pub fn arriving() -> Vec<Message> {
    vec![
        Message {
            app: "Descargas".to_string(),
            summary: "Descarga completa".to_string(),
            body: "informe-anual.pdf".to_string(),
            actions: vec![Action {
                key: DEFAULT_ACTION.to_string(),
                label: "Abrir".to_string(),
            }],
            ..Message::default()
        },
        Message {
            app: "Energía".to_string(),
            summary: "Batería baja".to_string(),
            body: "Queda un 10 %: conecta el cargador.".to_string(),
            urgency: Urgency::Critical,
            ..Message::default()
        },
    ]
}

pub fn bluetooth() -> Radio {
    Radio::On {
        link: Some("Teclado".to_string()),
    }
}

/// Los dispositivos emparejados: el de [`bluetooth`], conectado, y otros dos.
pub fn devices() -> Vec<Device> {
    let device = |id: &str, name: &str, kind: DeviceKind, battery: Option<u8>| Device {
        id: id.to_string(),
        name: name.to_string(),
        kind,
        connected: battery.is_some(),
        battery,
    };
    vec![
        device("teclado", "Teclado", DeviceKind::Keyboard, Some(80)),
        device("auriculares", "Auriculares", DeviceKind::Headphones, None),
        device("raton", "Ratón", DeviceKind::Mouse, None),
    ]
}

pub fn routes() -> Routes {
    let device = |name: &str, label: &str, kind: AudioKind, selected: bool| AudioDevice {
        name: name.to_string(),
        label: label.to_string(),
        kind,
        selected,
    };
    Routes {
        outputs: vec![
            device("altavoces", "Altavoces", AudioKind::Speaker, true),
            device("auriculares", "Auriculares", AudioKind::Headphones, false),
            device("pantalla", "Pantalla", AudioKind::Display, false),
        ],
        inputs: vec![
            device("micro", "Micrófono interno", AudioKind::Microphone, true),
            device("micro-usb", "Micrófono USB", AudioKind::Microphone, false),
        ],
    }
}

pub fn now_playing() -> NowPlaying {
    NowPlaying {
        title: "Noche abierta".to_string(),
        artist: "Radio Lab".to_string(),
        playing: true,
        artwork: None,
    }
}

/// Sábado 26 de diciembre de 2026, 20:31.
pub fn moment() -> Moment {
    Moment {
        year: 2026,
        month: 12,
        day: 26,
        weekday: 5,
        hour: 20,
        minute: 31,
        second: 0,
    }
}

/// Tres espacios de una pantalla de 1920 × 1080, con el primero en pantalla.
pub fn workspaces() -> Workspaces {
    let window = |class: &str, x: f32, width: f32, y: f32, height: f32| WindowBox {
        // Cada ventana, un nombre: el sitio que ocupa no se repite en la demostración.
        id: format!("{class}-{x}-{y}"),
        class: class.to_string(),
        rect: Rect {
            x,
            y,
            width,
            height,
        },
    };
    let space = |id: u32, windows: Vec<WindowBox>| Workspace { id, windows };
    Workspaces::new(
        vec![
            space(
                1,
                vec![
                    window(ACTIVE_WINDOW, 12.0, 942.0, 46.0, 1022.0),
                    window("terminal", 966.0, 942.0, 46.0, 1022.0),
                ],
            ),
            space(2, vec![window("Navigator", 12.0, 1896.0, 46.0, 1022.0)]),
            space(
                3,
                vec![
                    window("terminal", 12.0, 1264.0, 46.0, 1022.0),
                    window("pantalla", 1288.0, 620.0, 46.0, 505.0),
                    window("panel-de-control", 1288.0, 620.0, 563.0, 505.0),
                ],
            ),
        ],
        Some(1),
    )
}

pub fn apps() -> Vec<AppEntry> {
    let app =
        |id: &str, name: &str, aliases: &[&str], command: &[&str], class: Option<&str>| AppEntry {
            id: id.to_string(),
            name: name.to_string(),
            aliases: aliases.iter().map(|alias| alias.to_string()).collect(),
            command: command.iter().map(|word| word.to_string()).collect(),
            window_class: class.map(str::to_string),
            ..AppEntry::default()
        };
    vec![
        app(
            "org.gnome.Nautilus",
            "Archivos",
            &["Files", "Gestor de archivos"],
            &["nautilus", "--new-window"],
            Some(ACTIVE_WINDOW),
        ),
        app(
            "firefox",
            "Navegador web",
            &["Firefox", "Internet"],
            &["firefox"],
            Some("Navigator"),
        ),
        app(
            "pantalla",
            "Pantalla",
            &["Monitores", "Resolución"],
            &["ajustes", "pantalla"],
            None,
        ),
        app(
            "panel-de-control",
            "Panel de control",
            &[],
            &["panel"],
            None,
        ),
        app("terminal", "Terminal", &["Consola"], &["kitty"], None),
        app("calculadora", "Calculadora", &[], &["calc"], None),
        app("musica", "Música", &["Reproductor"], &["music"], None),
    ]
}
