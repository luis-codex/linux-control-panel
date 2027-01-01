//! Cuánto tinte necesita un cristal para que el texto que lleva encima se lea.

use super::{Color, Legend, MIN_CONTRAST, Material, Tinting};

#[cfg(test)]
mod tests;

/// Margen sobre [`MIN_CONTRAST`] con el que se calcula el tinte a medida: cubre lo que se
/// pierde al guardar la imagen con 8 bits por canal.
const MARGIN: f32 = 0.05;

/// Contraste del texto que peor se lee, con el tinte a `alpha` sobre `backdrop`.
pub fn contrast_at(material: &Material, alpha: f32, backdrop: Color, legends: &[Legend]) -> f32 {
    let glass = material.tint.with_alpha(alpha).over(backdrop);
    legends
        .iter()
        .map(|legend| Color::contrast(legend.ink, legend.fill.over(glass)))
        .fold(f32::INFINITY, f32::min)
}

/// Cobertura del tinte para que todos los textos de `legends` se lean sobre `backdrop`.
///
/// Devuelve la mínima entre `tint.a` y `tint_ceiling` que llega a [`MIN_CONTRAST`], o el techo.
fn coverage(material: &Material, backdrop: Color, legends: &[Legend]) -> f32 {
    let (mut low, mut high) = (material.tint.a, material.tint_ceiling);
    if contrast_at(material, low, backdrop, legends) >= MIN_CONTRAST {
        return low;
    }
    if contrast_at(material, high, backdrop, legends) < MIN_CONTRAST {
        return high;
    }
    for _ in 0..12 {
        let middle = (low + high) / 2.0;
        if contrast_at(material, middle, backdrop, legends) >= MIN_CONTRAST {
            high = middle;
        } else {
            low = middle;
        }
    }
    high
}

/// La regla de una pieza: cuánto tinte pide cada color de fondo para que sus textos se lean.
#[derive(Clone, Debug)]
pub struct Veil {
    material: Material,
    legends: Vec<Legend>,
    /// Solo si el material tiñe a la medida de cada punto.
    curve: Option<Curve>,
}

impl Veil {
    pub fn new(material: &Material, legends: &[Legend]) -> Self {
        let curve = match material.tinting {
            Tinting::Even => None,
            Tinting::Adaptive { knee } => Curve::new(material, legends, knee),
        };
        Self {
            material: *material,
            legends: legends.to_vec(),
            curve,
        }
    }

    pub fn material(&self) -> &Material {
        &self.material
    }

    /// Cobertura del tinte donde lo que se ve a través del cristal es `backdrop`. Nunca baja de
    /// la de serie del material ni pasa de su techo.
    pub fn at(&self, backdrop: Color) -> f32 {
        let (base, ceiling) = (self.material.tint.a, self.material.tint_ceiling);
        match &self.curve {
            Some(curve) => curve.at(backdrop).max(base).min(ceiling),
            None => coverage(&self.material, backdrop, &self.legends),
        }
    }
}

/// Curva de un tinte a medida. Resume cada color en un número, su distancia en gris al tinte, y
/// decide cuánta de esa distancia deja pasar el cristal.
///
/// El número se elige para pecar de prudente. Si el tinte aclara es la media ponderada de los
/// canales: como la curva de sRGB es convexa, la luminancia real nunca queda por debajo de la de
/// ese gris. Si oscurece, el gris de igual luminancia y el canal más alto del tinte. Los tests
/// comprueban las dos direcciones sobre una rejilla de colores.
#[derive(Clone, Copy, Debug)]
struct Curve {
    /// El tinte aclara lo que hay detrás (tinta oscura). Si no, lo oscurece (tinta clara).
    lifts: bool,
    /// Gris del tinte.
    tint: f32,
    /// Distancia al tinte hasta la que el texto se lee.
    limit: f32,
    /// Distancia hasta la que el cristal no tiñe nada.
    start: f32,
    /// Distancia del peor fondo: negro si el tinte aclara, blanco si oscurece.
    worst: f32,
}

impl Curve {
    /// `None` si no hay textos o si no todos son más oscuros (o más claros) que el tinte.
    fn new(material: &Material, legends: &[Legend], knee: f32) -> Option<Self> {
        let tint_luminance = material.tint.luminance();
        let lifts = tint_luminance > legends.first()?.ink.luminance();
        if legends
            .iter()
            .any(|legend| (tint_luminance > legend.ink.luminance()) != lifts)
        {
            return None;
        }
        let tint = if lifts {
            material.tint.luma()
        } else {
            material.tint.max_channel()
        };
        // Manda el texto más exigente.
        let limit = legends
            .iter()
            .map(|legend| Self::reach(legend, lifts, tint))
            .fold(f32::INFINITY, f32::min)
            .max(0.0);
        Some(Self {
            lifts,
            tint,
            limit,
            start: limit * knee.clamp(0.0, 1.0),
            worst: if lifts { tint } else { 1.0 - tint },
        })
    }

    /// Hasta qué distancia del tinte puede quedar el cristal para que `legend` se lea.
    fn reach(legend: &Legend, lifts: bool, tint: f32) -> f32 {
        let (ink, fill) = (legend.ink.luminance(), legend.fill);
        let through = 1.0 - fill.a;
        if through <= 0.0 {
            // Un relleno opaco tapa el cristal: da igual cómo quede.
            return f32::INFINITY;
        }
        let target = MIN_CONTRAST + MARGIN;
        if lifts {
            let under_the_text = Color::gray_of(target * (ink + 0.05) - 0.05);
            tint - (under_the_text - fill.a * fill.luma()) / through
        } else {
            let under_the_text = Color::gray_of((ink + 0.05) / target - 0.05);
            (under_the_text - fill.a * fill.max_channel()) / through - tint
        }
    }

    /// Cobertura para `backdrop`, sin recortar a los límites del material.
    fn at(&self, backdrop: Color) -> f32 {
        let distance = if self.lifts {
            self.tint - backdrop.luma()
        } else {
            Color::gray_of(backdrop.luminance()) - self.tint
        };
        if distance <= self.start {
            return 0.0;
        }
        // Lo que pasa de `start` se encoge hasta caber antes de `limit`, en proporción: lo
        // oscuro sigue siendo más oscuro que lo claro.
        let span = (self.worst - self.start).max(f32::EPSILON);
        let squeezed = ((distance - self.start) / span).min(1.0);
        let kept = self.start + (self.limit - self.start) * squeezed;
        1.0 - kept / distance
    }
}
