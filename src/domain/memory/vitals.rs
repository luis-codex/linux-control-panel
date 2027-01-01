//! Las constantes del equipo, en memoria.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::locked;
use crate::domain::vitals::{History, Vitals, VitalsPort};

/// Un equipo que dice siempre lo mismo, hasta que se le cambia.
pub struct MemoryVitals {
    vitals: Mutex<Vitals>,
    /// Lo que dice que dijo antes de que nadie mirase.
    past: History,
    reads: AtomicUsize,
    rests: AtomicUsize,
}

impl MemoryVitals {
    pub fn new(vitals: Vitals) -> Self {
        Self::remembering(vitals, History::default())
    }

    /// Uno que además recuerda lo que dijo antes de que nadie mirase.
    pub fn remembering(vitals: Vitals, past: History) -> Self {
        Self {
            vitals: Mutex::new(vitals),
            past,
            reads: AtomicUsize::new(0),
            rests: AtomicUsize::new(0),
        }
    }

    /// Desde ahora dice esto.
    pub fn set(&self, vitals: Vitals) {
        *locked(&self.vitals) = vitals;
    }

    /// Cuántas veces se le ha preguntado.
    pub fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    /// Cuántas veces se le ha dicho que ya nadie mira.
    pub fn rests(&self) -> usize {
        self.rests.load(Ordering::SeqCst)
    }
}

impl VitalsPort for MemoryVitals {
    fn read(&self) -> Vitals {
        self.reads.fetch_add(1, Ordering::SeqCst);
        locked(&self.vitals).clone()
    }

    fn rest(&self) {
        self.rests.fetch_add(1, Ordering::SeqCst);
    }

    fn past(&self) -> History {
        self.past.clone()
    }
}
