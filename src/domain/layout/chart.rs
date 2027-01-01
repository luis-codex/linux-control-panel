//! La gráfica de una constante: por dónde pasa su línea.

#[cfg(test)]
mod tests;

/// Un punto de una gráfica, en px desde su esquina de arriba a la izquierda.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub x: f32,
    pub y: f32,
}

/// Un tramo de la línea: una curva de Bézier que llega a `to` saliendo hacia `leaving` y
/// entrando desde `arriving`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    pub leaving: Dot,
    pub arriving: Dot,
    pub to: Dot,
}

/// La línea de una gráfica: dónde empieza y los tramos que la llevan hasta la última lectura.
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    pub start: Dot,
    pub bends: Vec<Bend>,
}

impl Trace {
    /// Donde acaba: la última lectura.
    pub fn end(&self) -> Dot {
        self.bends.last().map_or(self.start, |bend| bend.to)
    }

    /// La `y` de lo más alto por donde pasa. Como entre dos lecturas no pasa de ninguna, es la
    /// de una lectura.
    pub fn top(&self) -> f32 {
        self.bends
            .iter()
            .map(|bend| bend.to.y)
            .fold(self.start.y, f32::min)
    }
}

/// Dónde se pinta una gráfica: su tamaño y lo que cabe en ella.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plot {
    pub width: f32,
    pub height: f32,
    /// Lecturas que caben a lo ancho. La última va en el borde derecho y cada una de las de
    /// antes, un paso más a la izquierda: con menos lecturas, la línea empieza más tarde.
    pub slots: usize,
    /// Aire arriba y abajo: lo que la línea se saldría por gruesa.
    pub inset: f32,
}

impl Plot {
    /// A qué altura queda `share`, de 0 a 1.
    pub fn level(&self, share: f32) -> f32 {
        let share = if share.is_finite() {
            share.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.inset + (1.0 - share) * (self.height - 2.0 * self.inset)
    }

    /// Lo que hay a lo ancho entre dos lecturas seguidas.
    pub fn step(&self) -> f32 {
        if self.slots > 1 {
            self.width / (self.slots - 1) as f32
        } else {
            0.0
        }
    }

    /// La línea que pasa por `samples`, de 0 a 1 y de la más vieja a la más nueva; si no caben,
    /// por las últimas. Va suave, pero entre dos lecturas no sube ni baja más que ellas: no
    /// inventa picos. `None`: no hay lecturas.
    pub fn trace(&self, samples: &[f32]) -> Option<Trace> {
        let samples = &samples[samples.len().saturating_sub(self.slots)..];
        let step = self.step();
        let count = samples.len();
        let dots: Vec<Dot> = samples
            .iter()
            .enumerate()
            .map(|(index, share)| Dot {
                x: self.width - (count - 1 - index) as f32 * step,
                y: self.level(*share),
            })
            .collect();
        let start = *dots.first()?;
        let slopes = slopes(&dots, step);
        let bends = dots
            .windows(2)
            .zip(slopes.windows(2))
            .map(|(pair, slope)| Bend {
                leaving: Dot {
                    x: pair[0].x + step / 3.0,
                    y: pair[0].y + slope[0] * step / 3.0,
                },
                arriving: Dot {
                    x: pair[1].x - step / 3.0,
                    y: pair[1].y - slope[1] * step / 3.0,
                },
                to: pair[1],
            })
            .collect();
        Some(Trace { start, bends })
    }
}

/// Lo que sube o baja la línea por px al pasar por cada punto. En un pico o en un valle, nada;
/// entre dos tramos que van en el mismo sentido, su media armónica; y en los extremos, lo que
/// lleve su único tramo. Con eso cada curva se queda entre sus dos lecturas (Fritsch y Carlson).
fn slopes(dots: &[Dot], step: f32) -> Vec<f32> {
    if step <= 0.0 {
        return vec![0.0; dots.len()];
    }
    let rises: Vec<f32> = dots
        .windows(2)
        .map(|pair| (pair[1].y - pair[0].y) / step)
        .collect();
    (0..dots.len())
        .map(|index| {
            let before = index.checked_sub(1).and_then(|before| rises.get(before));
            match (before, rises.get(index)) {
                (Some(before), Some(after)) if before * after > 0.0 => {
                    2.0 * before * after / (before + after)
                }
                (Some(_), Some(_)) | (None, None) => 0.0,
                (Some(only), None) | (None, Some(only)) => *only,
            }
        })
        .collect()
}
