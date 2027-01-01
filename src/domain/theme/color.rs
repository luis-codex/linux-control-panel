//! Color sRGB con alfa recto, y el contraste de WCAG.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };
    pub const WHITE: Self = Self::hex(0xff_ff_ff);
    pub const BLACK: Self = Self::hex(0x00_00_00);

    /// `0xRRGGBB`, opaco.
    pub const fn hex(value: u32) -> Self {
        Self {
            r: ((value >> 16) & 0xff) as f32 / 255.0,
            g: ((value >> 8) & 0xff) as f32 / 255.0,
            b: (value & 0xff) as f32 / 255.0,
            a: 1.0,
        }
    }

    pub const fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    pub const fn rgb(self) -> [f32; 3] {
        [self.r, self.g, self.b]
    }

    pub const fn from_rgb(rgb: [f32; 3]) -> Self {
        Self {
            r: rgb[0],
            g: rgb[1],
            b: rgb[2],
            a: 1.0,
        }
    }

    /// Este color pintado encima de `base`, que se toma como opaco.
    pub fn over(self, base: Self) -> Self {
        let mix = |top: f32, bottom: f32| bottom + (top - bottom) * self.a;
        Self {
            r: mix(self.r, base.r),
            g: mix(self.g, base.g),
            b: mix(self.b, base.b),
            a: 1.0,
        }
    }

    /// El color que hay a `amount` del camino de este a `other`, de 0 a 1. Se mezcla lo que cada
    /// uno tapa, no sus canales sueltos: a medio camino de un transparente a un blanco hay un
    /// blanco a medias, no un gris. Así, pintado sobre cualquier fondo, pasa de uno a otro en
    /// línea recta.
    pub fn mix(self, other: Self, amount: f32) -> Self {
        let amount = amount.clamp(0.0, 1.0);
        if amount <= 0.0 {
            return self;
        }
        if amount >= 1.0 {
            return other;
        }
        let a = self.a + (other.a - self.a) * amount;
        if a <= f32::EPSILON {
            return other.with_alpha(0.0);
        }
        let channel =
            |from: f32, to: f32| (from * self.a * (1.0 - amount) + to * other.a * amount) / a;
        Self {
            r: channel(self.r, other.r),
            g: channel(self.g, other.g),
            b: channel(self.b, other.b),
            a,
        }
    }

    /// Luminancia relativa de WCAG 2.x.
    pub fn luminance(self) -> f32 {
        let linear = |channel: f32| {
            if channel <= 0.040_45 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }

    /// Media ponderada de los canales tal como están codificados. No es la luminancia, pero
    /// nunca la supera en un gris equivalente: sirve para acotarla por debajo.
    pub fn luma(self) -> f32 {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b
    }

    pub fn max_channel(self) -> f32 {
        self.r.max(self.g).max(self.b)
    }

    /// El gris, de 0 a 1, cuya luminancia relativa es `luminance`.
    pub fn gray_of(luminance: f32) -> f32 {
        let linear = luminance.clamp(0.0, 1.0);
        if linear <= 0.003_130_8 {
            linear * 12.92
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        }
    }

    /// Contraste de WCAG entre dos colores opacos, de 1 a 21.
    pub fn contrast(first: Self, second: Self) -> f32 {
        let (a, b) = (first.luminance(), second.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}
