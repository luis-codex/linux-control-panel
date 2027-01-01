//! Una lista en la que cada renglón entra y sale con movimiento: al entrar abre su hueco y al
//! salir lo cierra, y los demás se corren sin saltos. Quien pinta dice cuánto tiempo pasó.
//!
//! El hueco va por delante del renglón: al entrar, los vecinos se apartan y él aparece en el
//! sitio ya abierto; al salir, se funde y el hueco se cierra tras él. Las dos cosas a la vez,
//! con un solo muelle, pero nunca un renglón a medio ver encima de otro.

use super::Notice;
use crate::domain::motion::Presence;

/// Parte de su presencia que un renglón pasa sin verse, mientras se le abre el hueco.
const UNSEEN: f32 = 0.4;

/// Cuánto del hueco de un renglón está abierto con esa presencia: se adelanta a ella.
fn opened(presence: f32) -> f32 {
    let left = 1.0 - presence.clamp(0.0, 1.0);
    1.0 - left * left * left
}

/// Cuánto se ve un renglón con esa presencia: nada hasta [`UNSEEN`], y de ahí al final, del todo.
fn seen(presence: f32) -> f32 {
    let along = ((presence - UNSEEN) / (1.0 - UNSEEN)).clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}

/// Algo que va en una lista y sigue siendo lo mismo aunque cambie lo que dice.
pub trait Listed: Clone {
    fn same_as(&self, other: &Self) -> bool;
}

impl Listed for Notice {
    fn same_as(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

#[derive(Clone, Debug)]
struct Entry<T> {
    item: T,
    presence: Presence,
    height: f32,
    /// Dónde queda su borde de arriba cuando nada se mueve. El de uno que se va, donde estaba.
    rest: f32,
    leaving: bool,
}

/// Un renglón de la lista, en su sitio de ahora.
#[derive(Debug)]
pub struct Placed<'a, T = Notice> {
    pub item: &'a T,
    /// Su borde de arriba ahora, medido desde el de la lista.
    pub top: f32,
    /// Su borde de arriba cuando todo se pare; el de uno que se va, donde estaba.
    pub rest: f32,
    pub height: f32,
    /// De 0, no está, a 1, está del todo.
    pub presence: f32,
    /// Cuánto se ve, de 0 a 1: va por detrás de su hueco.
    pub shown: f32,
    /// Se está yendo: ya no hace nada al pulsarlo.
    pub leaving: bool,
}

// Solo lleva una referencia: se copia aunque el renglón no se pueda copiar.
impl<T> Clone for Placed<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Placed<'_, T> {}

#[derive(Clone, Debug)]
pub struct Stack<T = Notice> {
    entries: Vec<Entry<T>>,
    /// Hueco entre un renglón y el siguiente.
    gap: f32,
}

impl<T: Listed> Stack<T> {
    pub const fn new(gap: f32) -> Self {
        Self {
            entries: Vec::new(),
            gap,
        }
    }

    /// Una lista con esos renglones ya en su sitio: para pintar sin transiciones.
    pub fn settled(wanted: &[T], height: impl Fn(&T) -> f32, gap: f32) -> Self {
        let mut stack = Self::new(gap);
        stack.advance(wanted, height, None);
        stack
    }

    /// Pone la lista al día con los renglones que debe enseñar, del primero al último, y avanza
    /// `seconds` lo que entra y lo que sale. `None`: sin transición, todo llega y se va de golpe.
    pub fn advance(&mut self, wanted: &[T], height: impl Fn(&T) -> f32, seconds: Option<f32>) {
        let old = std::mem::take(&mut self.entries);
        let mut next: Vec<Entry<T>> = wanted
            .iter()
            .map(|item| {
                let known = old.iter().find(|entry| entry.item.same_as(item));
                Entry {
                    item: item.clone(),
                    presence: known.map_or(Presence::GONE, |entry| entry.presence),
                    height: height(item),
                    rest: 0.0,
                    leaving: false,
                }
            })
            .collect();
        // Los que se van siguen un momento detrás de quien tenían delante.
        let mut before: Option<usize> = None;
        for mut entry in old {
            let stays = next.iter().position(|kept| kept.item.same_as(&entry.item));
            before = Some(stays.unwrap_or_else(|| {
                let at = before.map_or(0, |index| index + 1);
                entry.leaving = true;
                next.insert(at, entry);
                at
            }));
        }
        let mut rest = 0.0;
        for entry in &mut next {
            match seconds {
                Some(seconds) => entry.presence.advance(!entry.leaving, seconds),
                None => entry.presence.settle(!entry.leaving),
            }
            if !entry.leaving {
                entry.rest = rest;
                rest += entry.height + self.gap;
            }
        }
        next.retain(|entry| !entry.presence.is_gone());
        self.entries = next;
    }

    /// Si ya nada entra ni sale.
    pub fn is_resting(&self) -> bool {
        self.entries.iter().all(|entry| entry.presence.is_resting())
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Cuánto hueco ocupa ahora un renglón, de 0 a 1. Con `still` no hay huecos a medias: quien
    /// pide menos movimiento ve fundirse los renglones, no correrse.
    fn room(entry: &Entry<T>, still: bool) -> f32 {
        match (still, entry.leaving) {
            (false, _) => opened(entry.presence.get()),
            (true, false) => 1.0,
            (true, true) => 0.0,
        }
    }

    /// Los renglones de arriba abajo, cada uno donde va ahora.
    pub fn placed(&self, still: bool) -> Vec<Placed<'_, T>> {
        let mut top = 0.0;
        self.entries
            .iter()
            .map(|entry| {
                let placed = Placed {
                    item: &entry.item,
                    top,
                    rest: entry.rest,
                    height: entry.height,
                    presence: entry.presence.get(),
                    // Sin huecos que se abran, el renglón se funde con su presencia sin más.
                    shown: if still {
                        entry.presence.get().clamp(0.0, 1.0)
                    } else {
                        seen(entry.presence.get())
                    },
                    leaving: entry.leaving,
                };
                top += (entry.height + self.gap) * Self::room(entry, still);
                placed
            })
            .collect()
    }

    /// Dónde empezaría ahora un renglón más, medido desde lo alto de la lista: lo que ocupan
    /// los que hay, cada uno con su hueco.
    pub fn end(&self, still: bool) -> f32 {
        self.entries
            .iter()
            .map(|entry| (entry.height + self.gap) * Self::room(entry, still))
            .sum()
    }

    /// Lo mismo cuando todo se pare.
    pub fn rest_end(&self) -> f32 {
        self.entries
            .iter()
            .filter(|entry| !entry.leaving)
            .map(|entry| entry.height + self.gap)
            .sum()
    }

    /// Alto de la lista ahora: hasta el borde de abajo del último renglón.
    pub fn extent(&self, still: bool) -> f32 {
        (self.end(still) - self.gap).max(0.0)
    }

    /// Alto de la lista cuando todo se pare.
    pub fn rest_extent(&self) -> f32 {
        (self.rest_end() - self.gap).max(0.0)
    }
}
