//! El movimiento como datos: los muelles con los que aparece cada pieza y cómo se pinta a medio
//! camino. Aquí no hay reloj ni GPUI: quien pinta dice cuánto tiempo pasó.
//!
//! Los valores siguen «Designing Fluid Interfaces» de Apple (WWDC 2018): muelles sin rebote
//! salvo que el gesto traiga impulso, y que se pueden interrumpir a medio camino porque
//! conservan la velocidad que llevaban.
//!
//! Qué se mueve y qué no sigue las reglas de Emil Kowalski para interfaces: lo que se abre con
//! el teclado o cien veces al día no se anima (el buscador, el cambio de espacio); lo que cuelga
//! de la barra llega en menos de un cuarto de segundo y se va antes; con un panel ya abierto, el
//! de al lado lo releva de golpe; y nada pasa de 300 ms.

use std::f32::consts::TAU;

mod cadence;
mod levels;
#[cfg(test)]
mod tests;

pub use cadence::Cadence;
pub use levels::{FLIP, Levels, level};

/// Un muelle con los dos números de Apple. `response`: segundos que tarda, más o menos, en
/// llegar. `damping`: con 1 llega sin pasarse; por debajo de 1 rebota.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub response: f32,
    pub damping: f32,
}

/// Un panel que aparece bajo la barra: rápido y sin rebote. A los 230 ms ya está quieto.
pub const APPEAR: Spring = Spring {
    response: 0.22,
    damping: 1.0,
};
/// Al irse, más corto: quien lo cierra ya está en otra cosa.
pub const VANISH: Spring = Spring {
    response: 0.16,
    damping: 1.0,
};
/// Un control que se abre para enseñar su detalle: recorre más y se toma algo más de tiempo,
/// sin llegar a los 300 ms.
pub const EXPAND: Spring = Spring {
    response: 0.28,
    damping: 1.0,
};
/// px que sube una pieza mientras aparece: viene de abajo.
pub const RISE: f32 = 8.0;
/// Parte del camino en la que una pieza acaba de hacerse opaca. Para entonces ya ha subido: el
/// último px lo sube a medio fundir, que es donde no se nota.
const FADE: f32 = 0.85;
/// Lo más que avanza un muelle entre dos fotogramas, en segundos: uno que llega tarde retrasa
/// el movimiento en vez de saltárselo.
pub const LONGEST_STEP: f32 = 1.0 / 30.0;
/// Lo que falta para dar un valor por llegado: menos no se ve.
const REST: f32 = 0.001;

/// Dónde va un valor animado y a qué velocidad, en unidades por segundo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    pub value: f32,
    pub velocity: f32,
}

impl Motion {
    pub const fn at(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
        }
    }
}

impl Spring {
    /// Dónde está `from` tras `seconds` camino de `target`. Es la solución exacta del muelle: da
    /// lo mismo en uno que en diez pasos, y al cambiar de destino sigue con la velocidad que
    /// traía.
    pub fn step(&self, from: Motion, target: f32, seconds: f32) -> Motion {
        let omega = TAU / self.response.max(0.01);
        let zeta = self.damping.clamp(0.05, 1.0);
        let (x, v, t) = (from.value - target, from.velocity, seconds.max(0.0));
        let (value, velocity) = if zeta >= 0.999 {
            let slope = v + omega * x;
            let decay = (-omega * t).exp();
            let at = x + slope * t;
            (at * decay, (slope - omega * at) * decay)
        } else {
            let rate = omega * (1.0 - zeta * zeta).sqrt();
            let lean = (v + zeta * omega * x) / rate;
            let decay = (-zeta * omega * t).exp();
            let (sin, cos) = (rate * t).sin_cos();
            (
                decay * (x * cos + lean * sin),
                decay
                    * ((lean * rate - zeta * omega * x) * cos
                        - (x * rate + zeta * omega * lean) * sin),
            )
        };
        Motion {
            value: target + value,
            velocity,
        }
    }

    /// Si ya no se mueve de forma que se vea.
    pub fn rests(&self, at: Motion, target: f32) -> bool {
        (at.value - target).abs() < REST && at.velocity.abs() * self.response < REST
    }
}

/// Cuánto está presente una pieza que aparece y desaparece: 0, no está; 1, está del todo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Presence {
    motion: Motion,
    wanted: bool,
}

impl Presence {
    pub const GONE: Self = Self {
        motion: Motion::at(0.0),
        wanted: false,
    };
    pub const HERE: Self = Self {
        motion: Motion::at(1.0),
        wanted: true,
    };

    pub fn get(&self) -> f32 {
        self.motion.value
    }

    fn target(&self) -> f32 {
        if self.wanted { 1.0 } else { 0.0 }
    }

    /// Avanza `seconds` hacia estar (`wanted`) o hacia no estar. Si cambia de idea a medio
    /// camino sigue desde donde iba, sin saltos.
    pub fn advance(&mut self, wanted: bool, seconds: f32) {
        self.wanted = wanted;
        let spring = if wanted { APPEAR } else { VANISH };
        let target = self.target();
        self.motion = spring.step(self.motion, target, seconds.clamp(0.0, LONGEST_STEP));
        if spring.rests(self.motion, target) {
            self.motion = Motion::at(target);
        }
    }

    /// Sin movimiento: ya está, o ya no está.
    pub fn settle(&mut self, wanted: bool) {
        self.wanted = wanted;
        self.motion = Motion::at(self.target());
    }

    /// Si ya llegó a donde iba.
    pub fn is_resting(&self) -> bool {
        self.motion == Motion::at(self.target())
    }

    /// Si ya se fue del todo: no hay nada que pintar.
    pub fn is_gone(&self) -> bool {
        !self.wanted && self.is_resting()
    }
}

/// `length`, en px lógicos, llevado al px entero más cercano de una pantalla de escala `scale`.
/// Lo que se mueve va en px enteros: con medios px, lo que lleva dentro una pieza se redondea
/// cada cosa por su lado y, a medio camino, bailan unas contra otras.
pub fn snap(length: f32, scale: f32) -> f32 {
    let scale = scale.max(f32::EPSILON);
    (length * scale).round() / scale
}

/// Cómo se pinta una pieza a medio aparecer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub opacity: f32,
    /// px por debajo de su sitio.
    pub rise: f32,
}

impl Pose {
    pub const SHOWN: Self = Self {
        opacity: 1.0,
        rise: 0.0,
    };

    /// La de una pieza con esa presencia. Con `still` no se mueve, solo se funde: es lo que ve
    /// quien pide menos movimiento.
    pub fn of(presence: f32, still: bool) -> Self {
        let left = 1.0 - presence.clamp(0.0, 1.0);
        Self {
            opacity: (presence / FADE).clamp(0.0, 1.0),
            // Sube con el cuadrado de lo que falta: deprisa y de una vez. Una pantalla no pinta
            // medios px, y la cola lenta de un muelle serían dos o tres saltos de un px, cada uno
            // a su aire, con la pieza ya opaca: eso se ve a tirones.
            rise: if still { 0.0 } else { left * left * RISE },
        }
    }

    /// La misma, con la subida en px enteros de una pantalla de escala `scale`: así todo lo que
    /// lleva la pieza sube a la vez. Con medios px cada cosa se redondea por su lado, y el
    /// texto, el cristal y los iconos saltan en fotogramas distintos.
    pub fn snapped(self, scale: f32) -> Self {
        let scale = scale.max(f32::EPSILON);
        Self {
            rise: (self.rise * scale).floor() / scale,
            ..self
        }
    }

    /// La misma pieza sin moverse: para lo que va detrás y solo se funde.
    pub fn in_place(self) -> Self {
        Self { rise: 0.0, ..self }
    }
}
