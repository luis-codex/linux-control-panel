//! La voz: dictar en la ventana activa y grabar reuniones para pasarlas a texto. Lo hace Hex, un
//! programa aparte que puede no estar instalado o no estar en marcha. Aquí va lo que se sabe de
//! él, lo que dicen sus dos controles del panel y lo que pide un clic en cada uno.

use std::time::Duration;

use super::layout::Control;
use super::shared::service::ServiceError;

#[cfg(test)]
mod tests;

/// Cada cuánto se le pregunta a Hex cómo está: de sus cambios no avisa.
pub const EVERY: Duration = Duration::from_secs(2);

/// Lo que dice un control bajo su nombre. Tiene que caber entero en su píldora (81 px a 11 px
/// de letra): lo que no cabe sale cortado.
pub const READY: &str = "Listo";
pub const LISTENING: &str = "Escuchando…";
pub const RECORDING: &str = "Grabando";
/// Sin puntos suspensivos: con ellos no cabe, y saldría «Transcribien…».
pub const TRANSCRIBING: &str = "Transcribiendo";
pub const UNAVAILABLE: &str = "No disponible";
/// Mientras Hex arranca porque se pulsó uno de sus controles con él apagado.
pub const STARTING: &str = "Abriendo…";
/// Hex no hizo lo que se le pidió.
pub const REFUSED: &str = "No se pudo";

/// El dictado: lo que se dice se escribe en la ventana activa.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dictation {
    /// Hex no dice cómo va.
    #[default]
    Unknown,
    Idle,
    /// Escucha.
    Listening,
    /// Ya no escucha: pasa a texto lo que oyó y lo pega.
    Transcribing,
}

impl Dictation {
    /// Nombre para los tests y los scripts.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Unknown => "unavailable",
            Self::Idle => "idle",
            Self::Listening => "listening",
            Self::Transcribing => "transcribing",
        }
    }
}

/// La grabación de una reunión.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Meeting {
    /// Las reuniones no están activadas en Hex, o no dice cómo van.
    #[default]
    Unavailable,
    Idle,
    /// Graba, o arranca para grabar.
    Recording,
    /// Ya no graba: pasa a texto lo grabado.
    Transcribing,
}

impl Meeting {
    /// Nombre para los tests y los scripts.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Unavailable => "unavailable",
            Self::Idle => "idle",
            Self::Recording => "recording",
            Self::Transcribing => "transcribing",
        }
    }
}

/// Cuál de los dos controles de la voz.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Dictation,
    Meeting,
}

impl Kind {
    pub const ALL: [Self; 2] = [Self::Dictation, Self::Meeting];

    pub fn name(self) -> &'static str {
        match self {
            Self::Dictation => "Dictado",
            Self::Meeting => "Reunión",
        }
    }

    /// El control del panel que lo lleva.
    pub fn control(self) -> Control {
        match self {
            Self::Dictation => Control::Dictation,
            Self::Meeting => Control::Meeting,
        }
    }

    /// El que lleva `control`, si es uno de los dos.
    pub fn of(control: Control) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.control() == control)
    }
}

/// Lo que se le pide a Hex.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Request {
    /// Que arranque.
    Start,
    /// Que empiece a escuchar o, si ya escuchaba, que pare y pegue el texto.
    ToggleDictation,
    RecordMeeting,
    /// Que deje de grabar la reunión y la pase a texto.
    StopMeeting,
}

/// Lo que enseña un control: lo que dice bajo su nombre y si va encendido.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    pub text: &'static str,
    pub lit: bool,
}

/// Lo que se sabe de Hex.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Voice {
    /// No está instalado. Es también lo que se supone hasta que contesta por primera vez.
    #[default]
    Missing,
    /// Está instalado y no está en marcha: se le puede arrancar.
    Stopped,
    /// No contesta, o contesta algo que no se entiende.
    Failed,
    /// En marcha.
    Running {
        dictation: Dictation,
        meeting: Meeting,
    },
}

impl Voice {
    /// En marcha y sin nada entre manos.
    pub const IDLE: Self = Self::Running {
        dictation: Dictation::Idle,
        meeting: Meeting::Idle,
    };

    /// Nombre para los tests y los scripts.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Stopped => "stopped",
            Self::Failed => "failed",
            Self::Running { .. } => "running",
        }
    }

    pub fn dictation(self) -> Dictation {
        match self {
            Self::Running { dictation, .. } => dictation,
            Self::Missing | Self::Stopped | Self::Failed => Dictation::Unknown,
        }
    }

    pub fn meeting(self) -> Meeting {
        match self {
            Self::Running { meeting, .. } => meeting,
            Self::Missing | Self::Stopped | Self::Failed => Meeting::Unavailable,
        }
    }

    /// Lo que enseña el control de `kind`. Se enciende mientras Hex anda con lo suyo.
    pub fn face(self, kind: Kind) -> Face {
        let (text, lit) = match kind {
            Kind::Dictation => match self.dictation() {
                Dictation::Unknown => (UNAVAILABLE, false),
                Dictation::Idle => (READY, false),
                Dictation::Listening => (LISTENING, true),
                Dictation::Transcribing => (TRANSCRIBING, true),
            },
            Kind::Meeting => match self.meeting() {
                Meeting::Unavailable => (UNAVAILABLE, false),
                Meeting::Idle => (READY, false),
                Meeting::Recording => (RECORDING, true),
                Meeting::Transcribing => (TRANSCRIBING, true),
            },
        };
        Face { text, lit }
    }

    /// Lo que pide un clic en el control de `kind`. `None`: nada, no hay qué pedirle.
    pub fn request(self, kind: Kind) -> Option<Request> {
        if self == Self::Stopped {
            return Some(Request::Start);
        }
        match kind {
            Kind::Dictation => match self.dictation() {
                Dictation::Idle | Dictation::Listening => Some(Request::ToggleDictation),
                // Lo que ya se pasa a texto acaba solo.
                Dictation::Unknown | Dictation::Transcribing => None,
            },
            Kind::Meeting => match self.meeting() {
                Meeting::Idle => Some(Request::RecordMeeting),
                Meeting::Recording => Some(Request::StopMeeting),
                Meeting::Unavailable | Meeting::Transcribing => None,
            },
        }
    }

    /// Cómo queda justo después de pedirle `request`, antes de que conteste.
    pub fn expecting(self, request: Request) -> Self {
        let Self::Running { dictation, meeting } = self else {
            return self;
        };
        let (dictation, meeting) = match (request, dictation, meeting) {
            (Request::ToggleDictation, Dictation::Idle, _) => (Dictation::Listening, meeting),
            (Request::ToggleDictation, Dictation::Listening, _) => {
                (Dictation::Transcribing, meeting)
            }
            (Request::RecordMeeting, _, Meeting::Idle) => (dictation, Meeting::Recording),
            (Request::StopMeeting, _, Meeting::Recording) => (dictation, Meeting::Transcribing),
            _ => (dictation, meeting),
        };
        Self::Running { dictation, meeting }
    }

    /// Si escucha un dictado: es lo que un clic en la barra puede parar.
    pub fn is_dictating(self) -> bool {
        self.dictation() == Dictation::Listening
    }
}

pub trait VoicePort: Send + Sync {
    /// Cómo está Hex. Puede tardar: lanza un programa. Que no esté instalado o que esté apagado
    /// no es un error, es lo que se enseña; un error es que no conteste o que no se le entienda.
    fn read(&self) -> Result<Voice, ServiceError>;
    /// Le pide `request` y espera a que conteste. Arrancar, y empezar o cerrar una reunión,
    /// pueden tardar varios segundos.
    fn ask(&self, request: Request) -> Result<(), ServiceError>;
}
