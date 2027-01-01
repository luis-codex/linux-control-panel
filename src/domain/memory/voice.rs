//! Hex, en memoria: hace como que dicta y graba reuniones, y apunta lo que se le pide.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::locked;
use crate::domain::shared::service::ServiceError;
use crate::domain::voice::{Dictation, Meeting, Request, Voice, VoicePort};

const PROGRAM: &str = "hex";

fn failed(detail: &str) -> ServiceError {
    ServiceError::Failed {
        command: PROGRAM.to_string(),
        detail: detail.to_string(),
    }
}

/// Un Hex que no escucha ni graba nada: solo cambia de estado como el de verdad. Lo dictado y
/// lo grabado quedan pasados a texto al momento.
pub struct MemoryVoice {
    voice: Mutex<Voice>,
    /// Lo que se le ha pedido, en orden.
    asked: Mutex<Vec<Request>>,
    /// Si no hace lo que se le pide, y si ni contesta cómo está.
    refuses: AtomicBool,
    silent: AtomicBool,
    reads: AtomicUsize,
}

impl MemoryVoice {
    pub fn new(voice: Voice) -> Self {
        Self {
            voice: Mutex::new(voice),
            asked: Mutex::new(Vec::new()),
            refuses: AtomicBool::new(false),
            silent: AtomicBool::new(false),
            reads: AtomicUsize::new(0),
        }
    }

    /// Desde ahora está así: como al dictar con su atajo, o al cerrarlo.
    pub fn set(&self, voice: Voice) {
        *locked(&self.voice) = voice;
    }

    /// Lo que se le ha pedido, en orden.
    pub fn asked(&self) -> Vec<Request> {
        locked(&self.asked).clone()
    }

    /// Cuántas veces se le ha preguntado cómo está.
    pub fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    /// Desde ahora no hace lo que se le pide (`true`), o vuelve a hacerlo.
    pub fn refuse(&self, refuses: bool) {
        self.refuses.store(refuses, Ordering::SeqCst);
    }

    /// Desde ahora no contesta cómo está (`true`), o vuelve a contestar.
    pub fn silence(&self, silent: bool) {
        self.silent.store(silent, Ordering::SeqCst);
    }
}

impl VoicePort for MemoryVoice {
    fn read(&self) -> Result<Voice, ServiceError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        if self.silent.load(Ordering::SeqCst) {
            return Err(failed("no contesta"));
        }
        Ok(*locked(&self.voice))
    }

    fn ask(&self, request: Request) -> Result<(), ServiceError> {
        locked(&self.asked).push(request);
        if self.refuses.load(Ordering::SeqCst) {
            return Err(failed("no quiso"));
        }
        let mut voice = locked(&self.voice);
        let (dictation, meeting) = match *voice {
            Voice::Missing => return Err(ServiceError::Missing(PROGRAM.to_string())),
            Voice::Stopped if request == Request::Start => {
                *voice = Voice::IDLE;
                return Ok(());
            }
            Voice::Stopped | Voice::Failed => return Err(failed("Hex no está en marcha")),
            Voice::Running { dictation, meeting } => (dictation, meeting),
        };
        // Como el de verdad, repetir una orden no cambia nada.
        let (dictation, meeting) = match (request, dictation, meeting) {
            (Request::ToggleDictation, Dictation::Idle, _) => (Dictation::Listening, meeting),
            (Request::ToggleDictation, Dictation::Listening, _) => (Dictation::Idle, meeting),
            (Request::RecordMeeting, _, Meeting::Unavailable) => {
                return Err(failed("las reuniones no están activadas"));
            }
            (Request::RecordMeeting, _, Meeting::Idle) => (dictation, Meeting::Recording),
            (Request::StopMeeting, _, Meeting::Recording) => (dictation, Meeting::Idle),
            _ => (dictation, meeting),
        };
        *voice = Voice::Running { dictation, meeting };
        Ok(())
    }
}
