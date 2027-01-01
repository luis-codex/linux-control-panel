//! Los dos temas como datos: un solo juego de tokens y cuatro juegos de valores.
//!
//! El diseño es el de macOS Tahoe en los dos: mismas formas, misma rejilla, mismos textos e
//! iconos. Un tema solo cambia el material del que están hechas las piezas.

use serde::{Deserialize, Serialize};

mod color;
#[cfg(test)]
mod tests;
mod values;
mod veil;

pub use color::Color;
pub use values::tokens;
pub use veil::{Veil, contrast_at};

/// Contraste mínimo del texto sobre cualquier cristal (WCAG 2.2, 1.4.3).
pub const MIN_CONTRAST: f32 = 4.5;
/// Contraste mínimo de un icono que indica estado (WCAG 2.2, 1.4.11).
pub const MIN_GLYPH_CONTRAST: f32 = 3.0;
/// Cuánto cubre, con la tinta de la barra, la marca del espacio de trabajo que está en pantalla.
const SPACE_MARKER: f32 = 0.2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeKind {
    /// macOS Tahoe: vidrio claro y flotante, con refracción y reflejos en el borde.
    #[default]
    LiquidGlass,
    /// El material de macOS Yosemite a Big Sur sobre el diseño de Tahoe: vidrio esmerilado mate,
    /// desenfoque fuerte, sin reflejos.
    Vibrancy,
}

impl ThemeKind {
    pub const ALL: [Self; 2] = [Self::LiquidGlass, Self::Vibrancy];

    pub fn label(self) -> &'static str {
        match self {
            Self::LiquidGlass => "Liquid Glass",
            Self::Vibrancy => "Vibrancy",
        }
    }

    /// Nombre para archivos y para `settings.toml`.
    pub fn slug(self) -> &'static str {
        match self {
            Self::LiquidGlass => "liquid-glass",
            Self::Vibrancy => "vibrancy",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Appearance {
    Light,
    #[default]
    Dark,
}

impl Appearance {
    pub const ALL: [Self; 2] = [Self::Light, Self::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Claro",
            Self::Dark => "Oscuro",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }
}

/// Fondo de la barra de menús. Lo elige el usuario, como en macOS.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BarStyle {
    /// Sin fondo, como viene en macOS Tahoe: se ve el fondo de pantalla.
    #[default]
    Transparent,
    /// Con el material del tema.
    WithBackground,
}

impl BarStyle {
    pub const ALL: [Self; 2] = [Self::Transparent, Self::WithBackground];

    pub fn label(self) -> &'static str {
        match self {
            Self::Transparent => "Transparente",
            Self::WithBackground => "Con fondo",
        }
    }

    /// Nombre para `settings.toml` y para los scripts.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Transparent => "transparent",
            Self::WithBackground => "with-background",
        }
    }
}

/// Cuánto se desenfoca lo que hay detrás.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blur {
    /// Se intuyen las formas del fondo.
    Soft,
    /// Quedan manchas: se adivina qué hay detrás, no se lee.
    Medium,
    /// Solo queda color.
    Strong,
}

/// Lente del borde: dobla hacia dentro lo que se ve cerca del canto.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    /// Ancho del canto curvo, en px lógicos.
    pub bulb: f32,
    /// Desplazamiento máximo, justo en el borde.
    pub displacement: f32,
    /// Separación relativa de rojo y azul.
    pub aberration: f32,
    /// Parte del tinte que pierde el filo, de 0 a 1: en el canto el cristal es más fino y deja
    /// pasar más luz. La pérdida se acaba a media lente; en esa franja no va texto.
    pub thinning: f32,
}

/// Reflejo del borde: más fuerte hacia la luz y un eco en el lado contrario.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rim {
    pub width: f32,
    pub primary: f32,
    pub secondary: f32,
    pub ambient: f32,
}

/// Cómo reparte una pieza el tinte que su texto necesita para leerse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tinting {
    /// Toda la pieza lleva el mismo: el que pide su peor punto.
    Even,
    /// Cada punto lleva el suyo: donde el fondo ya deja leer, el cristal queda limpio. `knee`,
    /// de 0 a 1, es la parte del margen de contraste que no se tiñe: con 0 el tinte sale parejo;
    /// con 1, todo lo que estorba al texto queda igual de claro (o de oscuro).
    Adaptive { knee: f32 },
}

/// Cómo se fabrica una pieza de cristal a partir de lo que tiene detrás.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub blur: Blur,
    /// Parte del fondo nítido que atraviesa el cristal, de 0 a 1.
    pub clarity: f32,
    pub saturation: f32,
    /// Tinte; su alfa es la cobertura mínima.
    pub tint: Color,
    /// Cobertura máxima a la que puede subir el tinte para que el texto se lea.
    pub tint_ceiling: f32,
    pub tinting: Tinting,
    pub lens: Option<Lens>,
    pub rim: Option<Rim>,
    /// Línea interior de 1 px, uniforme.
    pub hairline: Option<Color>,
    pub noise: f32,
}

impl Material {
    /// Este material sin cuerpo: deja el fondo tal cual, sin desenfoque, lente ni reflejo.
    /// Conserva el color del tinte, que solo aparece donde el texto no se leería.
    pub fn bared(&self) -> Self {
        Self {
            clarity: 1.0,
            saturation: 1.0,
            tint: self.tint.with_alpha(0.0),
            tinting: Tinting::Even,
            lens: None,
            rim: None,
            hairline: None,
            noise: 0.0,
            ..*self
        }
    }
}

/// El fondo desenfocado que queda detrás de un grupo de controles. No es una pieza: no tiene
/// canto, reflejo, sombra ni tinte, y hacia fuera se funde con lo nítido.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Haze {
    pub blur: Blur,
    /// Ancho de la franja en la que se funde con lo nítido, en px lógicos.
    pub feather: f32,
    /// Cuánto llega a tapar lo nítido donde está entero, de 0 a 1. Con menos de 1, lo de detrás
    /// se sigue viendo a través.
    pub body: f32,
}

/// Un texto y el relleno que lleva debajo, encima del cristal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Legend {
    pub ink: Color,
    pub fill: Color,
}

/// Los colores de las gráficas del monitor: uno por constante, para distinguirlas de un vistazo.
/// Lo que dicen va también en cifras: nada se sabe solo por el color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Series {
    pub processor: Color,
    pub memory: Color,
    pub graphics: Color,
    pub storage: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub y: f32,
    pub blur: f32,
    pub alpha: f32,
}

/// Todo lo que un componente necesita saber del tema.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub kind: ThemeKind,
    pub appearance: Appearance,
    /// Piezas grandes: Spotlight y el selector.
    pub sheet: Material,
    /// Un control del panel.
    pub tile: Material,
    /// La barra de menús cuando lleva fondo. Sin fondo se pinta con este material desnudo: ver
    /// [`Material::bared`].
    pub bar: Material,
    /// El fondo desenfocado del panel de control: va detrás de los controles y no es una pieza.
    pub haze: Haze,
    /// Sombra de las piezas que flotan; la barra no lleva.
    /// Sombras de una pieza: una ancha que la despega del fondo y una corta que le marca el borde.
    pub shadow: [Shadow; 2],
    pub label: Color,
    pub label_dim: Color,
    pub accent: Color,
    /// Rojo: el día de hoy en el calendario, lo que no salió y lo que se acaba.
    pub alert: Color,
    /// Naranja: el micrófono en uso, como lo señala macOS. En la barra lo llevan el dictado y
    /// la reunión, para no confundirse con el rojo de grabar la pantalla.
    pub mic: Color,
    pub series: Series,
    pub toggle_on: Color,
    pub toggle_on_glyph: Color,
    pub toggle_off: Color,
    pub toggle_off_glyph: Color,
    pub track: Color,
    pub track_fill: Color,
    /// Icono del deslizador.
    pub track_glyph: Color,
    /// Texto sobre `track_fill`.
    pub on_track_fill: Color,
    /// Fondo de la fila elegida en una lista.
    pub selection: Color,
    pub separator: Color,
}

impl Tokens {
    /// Textos que van sobre una pieza grande, cada uno con su relleno.
    pub fn sheet_legends(&self) -> [Legend; 3] {
        [
            Legend {
                ink: self.label_dim,
                fill: Color::TRANSPARENT,
            },
            Legend {
                ink: self.label_dim,
                fill: self.selection,
            },
            Legend {
                ink: self.label,
                fill: self.track,
            },
        ]
    }

    /// Textos que van sobre un control del panel.
    pub fn tile_legends(&self) -> [Legend; 1] {
        [Legend {
            ink: self.label_dim,
            fill: Color::TRANSPARENT,
        }]
    }

    /// Textos e iconos de la barra de menús: sueltos, sobre el resalte del elemento abierto o
    /// bajo el puntero, y el número del espacio de trabajo en pantalla sobre su marca. Todo lo
    /// que la barra escribe va con una de estas parejas: con ellas se calcula su velo.
    pub fn bar_legends(&self) -> [Legend; 3] {
        let legend = |fill| Legend {
            ink: self.label,
            fill,
        };
        [
            legend(Color::TRANSPARENT),
            legend(self.selection),
            legend(self.space_marker()),
        ]
    }

    /// La marca del espacio en pantalla, bajo su número en la barra: la tinta, a medio ver.
    pub fn space_marker(&self) -> Color {
        self.label.with_alpha(SPACE_MARKER)
    }
}
