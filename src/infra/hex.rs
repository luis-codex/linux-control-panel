//! La voz por Hex: se le pregunta cómo está con `hex status --json` y lo demás se le pide con
//! sus órdenes. Dictar y grabar reuniones es cosa suya; desde aquí solo se le habla.

use std::time::Duration;

use serde::Deserialize;

use crate::domain::shared::service::ServiceError;
use crate::domain::voice::{Dictation, Meeting, Request, Voice, VoicePort};
use crate::infra::shared::process::{self, PROMPT};

#[cfg(test)]
mod tests;

const PROGRAM: &str = "hex";
const STATUS: [&str; 2] = ["status", "--json"];
/// Con lo que sale `hex` cuando la aplicación no está en marcha.
const NOT_RUNNING: i32 = 3;
/// Lo más que se espera a lo que tarda: arrancar Hex, y empezar o cerrar una reunión, que
/// pueden tomarse 8 s. A lo demás se le espera lo de siempre.
const SLOW: Duration = Duration::from_secs(15);
/// Cuánto se cita de una respuesta que no se entiende.
const QUOTED: usize = 120;

pub struct HexVoice {
    program: String,
    /// Lo más que se espera a una orden corriente, y a una de las que tardan.
    prompt: Duration,
    slow: Duration,
}

impl HexVoice {
    pub fn new() -> Self {
        Self {
            program: PROGRAM.to_string(),
            prompt: PROMPT,
            slow: SLOW,
        }
    }

    /// Le da una orden y espera, no más de `limit`, a que diga que la hizo.
    fn tell(&self, args: &[&str], limit: Duration) -> Result<(), ServiceError> {
        let output = process::outcome(&self.program, args, limit)?;
        if output.status.success() {
            return Ok(());
        }
        Err(process::refusal(&self.program, args, &output))
    }
}

impl Default for HexVoice {
    fn default() -> Self {
        Self::new()
    }
}

impl VoicePort for HexVoice {
    fn read(&self) -> Result<Voice, ServiceError> {
        let output = match process::outcome(&self.program, &STATUS, self.prompt) {
            // Sin Hex instalado no hay voz, y eso no es un fallo.
            Err(ServiceError::Missing(_)) => return Ok(Voice::Missing),
            output => output?,
        };
        match output.status.code() {
            Some(0) => parse(&output.stdout).ok_or_else(|| ServiceError::Unreadable {
                command: [&[self.program.as_str()], &STATUS[..]].concat().join(" "),
                text: String::from_utf8_lossy(&output.stdout)
                    .trim()
                    .chars()
                    .take(QUOTED)
                    .collect(),
            }),
            Some(NOT_RUNNING) => Ok(Voice::Stopped),
            _ => Err(process::refusal(&self.program, &STATUS, &output)),
        }
    }

    fn ask(&self, request: Request) -> Result<(), ServiceError> {
        let args = command(request);
        match request {
            // Deja a Hex en marcha: escuchando lo que escribe no se sabría cuándo acabó la orden.
            Request::Start => process::settled(&self.program, args, self.slow),
            Request::ToggleDictation => self.tell(args, self.prompt),
            Request::RecordMeeting | Request::StopMeeting => self.tell(args, self.slow),
        }
    }
}

/// La orden de `hex` que hace `request`.
fn command(request: Request) -> &'static [&'static str] {
    match request {
        Request::Start => &["start"],
        Request::ToggleDictation => &["dictation", "toggle"],
        Request::RecordMeeting => &["meetings", "record"],
        Request::StopMeeting => &["meetings", "stop"],
    }
}

/// Lo que Hex cuenta de sí mismo: solo lo que aquí se usa. Lo que falte se toma por no dicho.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Status {
    capture: Activity,
    meeting: Activity,
    features: Features,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Activity {
    state: Option<String>,
}

#[derive(Deserialize)]
#[serde(default)]
struct Features {
    meetings: bool,
}

impl Default for Features {
    /// Si calla sobre las reuniones, vale lo que diga el estado de la reunión.
    fn default() -> Self {
        Self { meetings: true }
    }
}

/// Lee lo que escribe `hex status --json`. `None`: no es lo que se esperaba de él.
fn parse(written: &[u8]) -> Option<Voice> {
    // Tiene que ser un objeto: de una lista, serde sacaría uno con todo por decir.
    let said: serde_json::Value = serde_json::from_slice(written).ok()?;
    let status: Status = said
        .is_object()
        .then(|| serde_json::from_value(said).ok())??;
    let dictation = match status.capture.state.as_deref() {
        Some("idle") => Dictation::Idle,
        Some("recording") => Dictation::Listening,
        Some("transcribing") => Dictation::Transcribing,
        // «unknown», o un estado que aquí no se conoce.
        _ => Dictation::Unknown,
    };
    let meeting = match status.meeting.state.as_deref() {
        _ if !status.features.meetings => Meeting::Unavailable,
        Some("idle") => Meeting::Idle,
        // Arrancando ya cuenta como grabando.
        Some("starting" | "recording") => Meeting::Recording,
        Some("stopping" | "transcribing") => Meeting::Transcribing,
        _ => Meeting::Unavailable,
    };
    Some(Voice::Running { dictation, meeting })
}
