//! El monitor del equipo: la pieza que cuelga de sus cifras en la barra y crece hacia abajo con
//! sus renglones.

use super::{Layout, Rect};

/// Radio de la pieza y aire por dentro: arriba y abajo, y a cada lado.
pub const MONITOR_RADIUS: f32 = 22.0;
pub const MONITOR_PAD: (f32, f32) = (12.0, 18.0);
/// Alto de la pista de un medidor y de las barras de los hilos del procesador.
pub const METER: f32 = 6.0;
pub const CORES: f32 = 14.0;
/// Hueco entre las barras de dos hilos.
const CORE_GAP: f32 = 2.0;
/// Alto de la gráfica del procesador y de las demás, y grosor de la línea en la que se apoyan.
pub const CHART: (f32, f32) = (56.0, 40.0);
pub const CHART_BASE: f32 = 1.0;
/// Grosor de la línea de una gráfica, y radios del punto de su última lectura y de su halo.
pub const CHART_LINE: f32 = 2.0;
pub const CHART_DOT: (f32, f32) = (2.5, 5.0);
/// Ancho que se le guarda a la escala, a la derecha de cada gráfica.
pub const CHART_SCALE: f32 = 34.0;

/// Un renglón del monitor. De ellos sale el alto de la pieza.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonitorLine {
    /// El nombre de una constante y, a la derecha, su cifra.
    Title,
    /// La gráfica de una constante, con su escala a la derecha. `tall`: la del procesador.
    Chart {
        tall: bool,
    },
    /// De cuándo a cuándo va la gráfica de encima.
    Axis,
    /// Qué es cada barra de las de debajo y cuál es la más alta.
    Legend,
    /// Una barra por hilo del procesador.
    Cores,
    /// El nombre de un disco y, a la derecha, lo lleno que va.
    Name,
    /// Un medidor: cuánto de lleno.
    Meter,
    /// Una línea de letra pequeña.
    Note,
    Separator,
}

impl MonitorLine {
    pub const fn height(self) -> f32 {
        match self {
            Self::Title => 24.0,
            Self::Chart { tall } => Self::plot(tall) + CHART_BASE,
            Self::Axis => 15.0,
            // Con aire por encima: lo despega de la gráfica.
            Self::Legend => 24.0,
            Self::Cores => CORES + 6.0,
            Self::Name => 20.0,
            Self::Meter => 12.0,
            Self::Note => 20.0,
            Self::Separator => 15.0,
        }
    }

    /// Alto de la gráfica en sí, sin la línea en la que se apoya.
    pub const fn plot(tall: bool) -> f32 {
        if tall { CHART.0 } else { CHART.1 }
    }
}

/// Cómo van las barras de los hilos: ancho de cada una, hueco entre dos y sangría, que las
/// centra. Todo en px enteros, para que salgan nítidas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Columns {
    pub bar: f32,
    pub gap: f32,
    pub inset: f32,
}

/// Reparte `count` barras en `width` px. `None`: no hay barras, o no cabe ni un px de cada una.
pub fn columns(count: usize, width: f32) -> Option<Columns> {
    if count == 0 {
        return None;
    }
    let count = count as f32;
    let pitch = ((width + CORE_GAP) / count).floor();
    let bar = pitch - CORE_GAP;
    if bar < 1.0 {
        return None;
    }
    let block = count * pitch - CORE_GAP;
    Some(Columns {
        bar,
        gap: CORE_GAP,
        inset: ((width - block) / 2.0).floor(),
    })
}

impl Layout {
    /// El monitor con esos renglones. Cuelga centrado bajo `spot`, la x del centro de sus cifras
    /// en la barra, sin salirse de ella; mientras no se sabe dónde están, en la columna del panel
    /// de control.
    pub fn monitor(&self, spot: Option<f32>, lines: &[MonitorLine]) -> Rect {
        let width = self.panel.width;
        let rows: f32 = lines.iter().map(|line| line.height()).sum();
        let x = match spot {
            Some(spot) => (spot - width / 2.0)
                .min(self.capsule.right() - width)
                .max(self.capsule.x)
                .round(),
            None => self.panel.x,
        };
        Rect {
            x,
            y: self.menu.1,
            width,
            height: 2.0 * MONITOR_PAD.0 + rows,
        }
    }
}
