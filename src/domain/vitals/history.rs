//! Lo que han ido diciendo las constantes del equipo: las últimas lecturas de cada una, para
//! pintar su gráfica.

use std::collections::VecDeque;
use std::time::Duration;

use super::{EVERY, Vitals};

#[cfg(test)]
mod tests;

/// Lecturas que se guardan de cada constante: la de ahora y las sesenta de antes.
pub const KEPT: usize = 61;
/// El tiempo que cabe en ellas: de la más vieja a la de ahora, dos minutos.
pub const SPAN: Duration = Duration::from_secs(EVERY.as_secs() * (KEPT as u64 - 1));

/// Las últimas lecturas de una constante, de 0 a 1, de la más vieja a la más nueva.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trail(VecDeque<f32>);

impl Trail {
    /// Con estas lecturas, de la más vieja a la más nueva. Si no caben, se quedan las últimas.
    pub fn of(samples: impl IntoIterator<Item = f32>) -> Self {
        let mut trail = Self::default();
        for sample in samples {
            trail.push(sample);
        }
        trail
    }

    /// Anota una lectura. Si ya no cabe, se cae la más vieja.
    pub fn push(&mut self, sample: f32) {
        // Lo que no es un número no se puede pintar: cuenta como nada.
        let sample = if sample.is_finite() {
            sample.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if self.0.len() == KEPT {
            self.0.pop_front();
        }
        self.0.push_back(sample);
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// La más nueva.
    pub fn last(&self) -> Option<f32> {
        self.0.back().copied()
    }

    /// Todas, de la más vieja a la más nueva.
    pub fn samples(&self) -> Vec<f32> {
        self.0.iter().copied().collect()
    }
}

/// Lo que han ido diciendo el procesador, la memoria y la gráfica.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct History {
    pub cpu: Trail,
    pub memory: Trail,
    pub gpu: Trail,
}

impl History {
    /// Anota una lectura del equipo. Lo que esta vez no se pudo leer pierde lo que llevaba: su
    /// gráfica no junta lo de antes con lo de después como si entre medias no hubiera pasado
    /// nada.
    pub fn note(&mut self, vitals: &Vitals) {
        let note = |trail: &mut Trail, sample: Option<f32>| match sample {
            Some(sample) => trail.push(sample),
            None => trail.clear(),
        };
        note(&mut self.cpu, vitals.cpu.as_ref().map(|cpu| cpu.busy));
        note(&mut self.memory, vitals.memory.map(|memory| memory.share()));
        note(&mut self.gpu, vitals.gpu.as_ref().map(|gpu| gpu.busy));
    }
}

/// Un rato, como se rotula en una gráfica: `2 min`, `45 s`, `1 h`. Va en la unidad más
/// grande que lo dice sin partirlo.
pub fn lapse(span: Duration) -> String {
    let seconds = span.as_secs();
    if seconds >= 3600 && seconds.is_multiple_of(3600) {
        format!("{} h", seconds / 3600)
    } else if seconds >= 60 && seconds.is_multiple_of(60) {
        format!("{} min", seconds / 60)
    } else {
        format!("{seconds} s")
    }
}
