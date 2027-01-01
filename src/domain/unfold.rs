//! El panel de control entre enseñar sus controles y enseñar el detalle de uno: la pieza del
//! control pulsado crece hasta ser la del detalle y las demás se apartan. Aquí no hay reloj ni
//! GPUI: quien pinta dice cuánto tiempo pasó.

use super::detail::Detail;
use super::layout::{self, Rect};
use super::motion::{EXPAND, LONGEST_STEP, Motion, Spring};

#[cfg(test)]
mod tests;

/// Al volver a los controles, algo más corto: quien vuelve ya sabe lo que hay.
const COLLAPSE: Spring = Spring {
    response: 0.26,
    damping: 1.0,
};
/// Tramos del recorrido, de 0 a 1, en los que cambia la opacidad de cada cosa: los controles se
/// van primero, la pieza que crece toma su material enseguida y el contenido del detalle llega
/// en cuanto hay sitio para su primera línea, para que la pieza no crezca vacía.
const TILES_LEAVE: (f32, f32) = (0.0, 0.45);
const LEAD_ARRIVES: (f32, f32) = (0.0, 0.3);
const CONTENT_ARRIVES: (f32, f32) = (0.2, 0.7);
/// Parte del recorrido en la que el fondo desenfocado nuevo acaba de aparecer; en el resto se
/// va el anterior. Así en ningún momento falta fondo detrás de las piezas.
const HAZE_TURN: f32 = 0.6;

fn ramp(at: f32, (from, to): (f32, f32)) -> f32 {
    ((at - from) / (to - from)).clamp(0.0, 1.0)
}

fn mix(from: f32, to: f32, at: f32) -> f32 {
    from + (to - from) * at
}

/// Una pieza de cristal: dónde va y el radio de sus esquinas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

impl Shape {
    /// La pieza a `at` del camino, de 0 a 1, entre esta y `other`.
    pub fn toward(self, other: Shape, at: f32) -> Shape {
        Shape {
            rect: Rect {
                x: mix(self.rect.x, other.rect.x, at),
                y: mix(self.rect.y, other.rect.y, at),
                width: mix(self.rect.width, other.rect.width, at),
                height: mix(self.rect.height, other.rect.height, at),
            },
            radius: mix(self.radius, other.radius, at),
        }
    }

    /// La misma, con los bordes en px enteros de una pantalla de escala `scale`. Así el cristal
    /// de cada fotograma se fabrica justo de su tamaño: estirar el de otro tamaño se ve a saltos
    /// cada vez que se cambia por el siguiente.
    pub fn snapped(self, scale: f32) -> Shape {
        Shape {
            rect: layout::snapped(self.rect, scale),
            ..self
        }
    }
}

/// Cuánto se ve de dos fondos desenfocados mientras uno releva al otro: primero aparece el
/// nuevo sobre el anterior y luego se va el anterior.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Relay {
    pub old: f32,
    pub new: f32,
}

impl Relay {
    pub fn at(progress: f32) -> Self {
        Self {
            old: 1.0 - ramp(progress, (HAZE_TURN, 1.0)),
            new: ramp(progress, (0.0, HAZE_TURN)),
        }
    }
}

/// Cómo va el panel entre los controles y un detalle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unfold {
    /// 0: los controles; 1: el detalle.
    open: Motion,
    /// Alto de la pieza del detalle, que cambia con sus renglones, y desde cuál viene.
    height: Motion,
    height_from: f32,
    /// A dónde va: si se pide un detalle y con qué alto.
    wanted: bool,
    wanted_height: f32,
    /// El detalle que se enseña, o el último que se enseñó: mientras se cierra sigue a la vista.
    detail: Option<Detail>,
}

impl Default for Unfold {
    fn default() -> Self {
        Self::CONTROLS
    }
}

impl Unfold {
    /// El panel con sus controles a la vista.
    pub const CONTROLS: Self = Self {
        open: Motion::at(0.0),
        height: Motion::at(0.0),
        height_from: 0.0,
        wanted: false,
        wanted_height: 0.0,
        detail: None,
    };

    /// Ya en su sitio, sin movimiento: `wanted` es el detalle pedido y el alto de su pieza.
    pub fn settled(wanted: Option<(Detail, f32)>) -> Self {
        let mut unfold = Self::CONTROLS;
        unfold.settle(wanted);
        unfold
    }

    pub fn settle(&mut self, wanted: Option<(Detail, f32)>) {
        self.aim(wanted);
        self.open = Motion::at(if self.wanted { 1.0 } else { 0.0 });
        self.height = Motion::at(self.wanted_height);
        self.height_from = self.wanted_height;
    }

    /// Avanza `seconds` hacia `wanted`. Si cambia de idea a medio camino sigue desde donde iba.
    pub fn advance(&mut self, wanted: Option<(Detail, f32)>, seconds: f32) {
        self.aim(wanted);
        let seconds = seconds.clamp(0.0, LONGEST_STEP);
        let (spring, target) = if self.wanted {
            (EXPAND, 1.0)
        } else {
            (COLLAPSE, 0.0)
        };
        self.open = spring.step(self.open, target, seconds);
        if spring.rests(self.open, target) {
            self.open = Motion::at(target);
        }
        self.height = EXPAND.step(self.height, self.wanted_height, seconds);
        // El alto va en px: medio px ya no se ve.
        if (self.height.value - self.wanted_height).abs() < 0.5 && self.height.velocity.abs() < 4.0
        {
            self.height = Motion::at(self.wanted_height);
            self.height_from = self.wanted_height;
        }
    }

    fn aim(&mut self, wanted: Option<(Detail, f32)>) {
        self.wanted = wanted.is_some();
        let Some((detail, height)) = wanted else {
            return;
        };
        // Con los controles a la vista, o al pasar de un detalle a otro, el alto no tiene de
        // dónde venir: el detalle sale ya con el suyo.
        if self.open == Motion::at(0.0) || self.detail != Some(detail) {
            self.height = Motion::at(height);
            self.height_from = height;
        } else if height != self.wanted_height {
            self.height_from = self.height.value;
        }
        self.detail = Some(detail);
        self.wanted_height = height;
    }

    pub fn is_resting(&self) -> bool {
        let target = if self.wanted { 1.0 } else { 0.0 };
        self.open == Motion::at(target) && self.height == Motion::at(self.wanted_height)
    }

    /// Cuánto hay de detalle: 0, los controles; 1, el detalle entero.
    pub fn open(&self) -> f32 {
        self.open.value
    }

    /// El detalle que hay que pintar, si se ve algo de él.
    pub fn detail(&self) -> Option<Detail> {
        self.detail.filter(|_| self.open.value > 0.0)
    }

    /// Alto de la pieza del detalle ahora, y el que tendrá al acabar.
    pub fn height(&self) -> f32 {
        self.height.value
    }

    pub fn wanted_height(&self) -> f32 {
        self.wanted_height
    }

    /// Opacidad de los controles, de la pieza que crece y del contenido del detalle.
    pub fn tiles(&self) -> f32 {
        1.0 - ramp(self.open.value, TILES_LEAVE)
    }

    pub fn lead(&self) -> f32 {
        ramp(self.open.value, LEAD_ARRIVES)
    }

    pub fn content(&self) -> f32 {
        ramp(self.open.value, CONTENT_ARRIVES)
    }

    /// El relevo entre el fondo desenfocado de los controles y el del detalle.
    pub fn haze(&self) -> Relay {
        Relay::at(self.open.value)
    }

    /// El relevo entre el fondo del detalle con el alto del que viene y con el que tendrá, y ese
    /// alto de partida. `None`: el alto no está cambiando.
    pub fn haze_growing(&self) -> Option<(f32, Relay)> {
        let span = self.wanted_height - self.height_from;
        if span.abs() < 0.5 {
            return None;
        }
        let progress = ((self.height.value - self.height_from) / span).clamp(0.0, 1.0);
        Some((self.height_from, Relay::at(progress)))
    }
}
