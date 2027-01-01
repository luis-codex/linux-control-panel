//! Los controles que cambian con movimiento: un interruptor recorre su carril, un disco pasa de
//! un color a otro y el tirador del volumen va a su sitio, en vez de saltar.

use super::{LONGEST_STEP, Motion, Spring};

#[cfg(test)]
mod tests;

/// El cambio de un control: lo empuja un clic, no un gesto con impulso, así que no rebota; y es
/// corto, porque responde a quien lo pulsa.
pub const FLIP: Spring = Spring {
    response: 0.2,
    damping: 1.0,
};

/// El nivel de un control de dos posiciones: 1, encendido; 0, apagado.
pub const fn level(on: bool) -> f32 {
    if on { 1.0 } else { 0.0 }
}

/// Por dónde va cada control que se ve, con la clave `K` que le ponga quien los pinta.
#[derive(Clone, Debug)]
pub struct Levels<K> {
    /// Cada control: por dónde va y a dónde.
    knobs: Vec<(K, Motion, f32)>,
}

impl<K> Default for Levels<K> {
    fn default() -> Self {
        Self { knobs: Vec::new() }
    }
}

impl<K: Copy + PartialEq> Levels<K> {
    /// Por dónde pintar `key`, que está en `target`. Uno que no se sigue está ya donde dice.
    pub fn get(&self, key: K, target: f32) -> f32 {
        self.knobs
            .iter()
            .find(|(known, ..)| *known == key)
            .map_or(target, |(_, motion, _)| motion.value)
    }

    /// Avanza `step` segundos los controles de `showing`, cada uno hacia donde está; sin `step`,
    /// de golpe. Uno que se ve por primera vez está ya en su sitio: se mueve el cambio, no la
    /// llegada. Los que ya no se ven se olvidan.
    pub fn advance(&mut self, showing: &[(K, f32)], step: Option<f32>) {
        let before = std::mem::take(&mut self.knobs);
        self.knobs = showing
            .iter()
            .map(|&(key, target)| {
                let known = before.iter().find(|(known, ..)| *known == key);
                let motion = match (known, step) {
                    (Some((_, motion, _)), Some(seconds)) => {
                        let next = FLIP.step(*motion, target, seconds.clamp(0.0, LONGEST_STEP));
                        if FLIP.rests(next, target) {
                            Motion::at(target)
                        } else {
                            next
                        }
                    }
                    _ => Motion::at(target),
                };
                (key, motion, target)
            })
            .collect();
    }

    /// Si todos llegaron ya a donde iban.
    pub fn is_resting(&self) -> bool {
        self.knobs
            .iter()
            .all(|(_, motion, target)| *motion == Motion::at(*target))
    }
}
