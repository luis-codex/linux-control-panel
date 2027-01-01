//! Lo que el panel ofrece capturar y grabar: los botones del detalle de captura y, debajo, los
//! ajustes de la grabación.

use super::detail::{self, Glyph, Row, Section};
use super::recording::{Fps, Quality, Recording};
use super::screen::Area;

#[cfg(test)]
mod tests;

/// Cómo está la grabación de la pantalla.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recorder {
    /// En este equipo no hay con qué grabar.
    Missing,
    Idle,
    Recording,
}

/// Lo que hace un botón del detalle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Guardar una imagen.
    Shoot(Area),
    /// Empezar a grabar: la pantalla entera o, con `region`, una zona.
    Record { region: bool },
    /// Dejar de grabar.
    Stop,
}

impl Choice {
    pub const ALL: [Self; 6] = [
        Self::Shoot(Area::Screen),
        Self::Shoot(Area::Region),
        Self::Shoot(Area::Window),
        Self::Record { region: false },
        Self::Record { region: true },
        Self::Stop,
    ];

    /// Con qué se nombra su botón.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Shoot(Area::Screen) => "shoot-screen",
            Self::Shoot(Area::Region) => "shoot-region",
            Self::Shoot(Area::Window) => "shoot-window",
            Self::Record { region: false } => "record-screen",
            Self::Record { region: true } => "record-region",
            Self::Stop => "record-stop",
        }
    }

    /// El botón que se llama `id`.
    pub fn of(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|choice| choice.id() == id)
    }
}

/// Los botones del detalle, en sus grupos. Con `windows`, hay ventanas entre las que elegir.
/// Mientras se graba, lo único que se ofrece de grabar es parar.
pub fn sections(windows: bool, recorder: Recorder) -> Vec<Section> {
    let button = |choice: Choice, glyph: Glyph, title: &str| Row {
        id: choice.id().to_string(),
        glyph,
        title: title.to_string(),
        note: None,
        lit: choice == Choice::Stop,
        locked: false,
    };
    let mut shots = vec![
        button(Choice::Shoot(Area::Screen), Glyph::Screen, "Pantalla"),
        button(Choice::Shoot(Area::Region), Glyph::Region, "Selección"),
    ];
    if windows {
        shots.push(button(
            Choice::Shoot(Area::Window),
            Glyph::Window,
            "Ventana",
        ));
    }
    let recording = match recorder {
        Recorder::Missing => None,
        Recorder::Idle => Some((
            "Grabar",
            vec![
                button(Choice::Record { region: false }, Glyph::Record, "Pantalla"),
                button(
                    Choice::Record { region: true },
                    Glyph::RecordRegion,
                    "Selección",
                ),
            ],
        )),
        Recorder::Recording => Some((
            "Grabando",
            vec![button(Choice::Stop, Glyph::Stop, "Detener")],
        )),
    };
    detail::sections([("Capturar", shots)].into_iter().chain(recording))
}

/// Título del grupo de los ajustes.
pub const SETTINGS: &str = "Ajustes de grabación";

/// Un ajuste de la grabación que se cambia desde el detalle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tweak {
    Quality(Quality),
    Fps(Fps),
    /// Grabar lo que suena en el equipo, o dejar de grabarlo.
    SystemAudio,
    /// Lo mismo con el micrófono.
    Microphone,
}

impl Tweak {
    /// Con qué se nombra lo que lo cambia.
    pub fn id(self) -> String {
        match self {
            Self::Quality(quality) => format!("quality-{}", quality.slug()),
            Self::Fps(fps) => format!("fps-{}", fps.get()),
            Self::SystemAudio => "system-audio".to_string(),
            Self::Microphone => "microphone".to_string(),
        }
    }

    /// Cómo queda `recording` con este ajuste.
    pub fn applied(self, recording: Recording) -> Recording {
        match self {
            Self::Quality(quality) => Recording {
                quality,
                ..recording
            },
            Self::Fps(fps) => Recording { fps, ..recording },
            Self::SystemAudio => Recording {
                system_audio: !recording.system_audio,
                ..recording
            },
            Self::Microphone => Recording {
                microphone: !recording.microphone,
                ..recording
            },
        }
    }
}

/// Una de las cosas entre las que se elige en un ajuste.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub tweak: Tweak,
    pub label: String,
    pub chosen: bool,
}

/// Con qué se cambia un ajuste.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    /// Se elige una cosa entre varias.
    OneOf(Vec<Segment>),
    /// Sí o no.
    Switch { tweak: Tweak, on: bool },
}

/// Un ajuste de la grabación, como se enseña.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    pub title: &'static str,
    pub pick: Pick,
}

/// Los ajustes de la grabación, de arriba abajo, con `recording` elegido.
pub fn settings(recording: Recording) -> Vec<Setting> {
    let qualities = Quality::ALL.map(|quality| Segment {
        tweak: Tweak::Quality(quality),
        label: quality.label().to_string(),
        chosen: quality == recording.quality,
    });
    let mut rates = Fps::CHOICES.to_vec();
    // Lo que se escribió a mano en el archivo de ajustes también se ve, y elegido.
    if !rates.contains(&recording.fps) {
        rates.push(recording.fps);
        rates.sort();
    }
    let rates = rates.into_iter().map(|fps| Segment {
        tweak: Tweak::Fps(fps),
        label: fps.get().to_string(),
        chosen: fps == recording.fps,
    });
    vec![
        Setting {
            title: "Calidad",
            pick: Pick::OneOf(qualities.to_vec()),
        },
        Setting {
            title: "FPS",
            pick: Pick::OneOf(rates.collect()),
        },
        Setting {
            title: "Sonido del equipo",
            pick: Pick::Switch {
                tweak: Tweak::SystemAudio,
                on: recording.system_audio,
            },
        },
        Setting {
            title: "Micrófono",
            pick: Pick::Switch {
                tweak: Tweak::Microphone,
                on: recording.microphone,
            },
        },
    ]
}
