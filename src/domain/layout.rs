//! Geometría de la barra y de los paneles, en px lógicos de pantalla. Es la misma para los dos
//! temas.

mod chart;
mod detail;
mod hud;
mod monitor;
mod notices;
mod spaces;
#[cfg(test)]
mod tests;

pub use chart::{Bend, Dot, Plot, Trace};
pub use detail::{DETAIL_DISC, DETAIL_PAD, DETAIL_ROW_RADIUS, DetailLine, DetailPlace};
pub use hud::{HUD_FILL, HUD_GLYPH, HUD_RADIUS, HUD_TICK, HUD_TICKS, HUD_TRACK, HudPlace};
pub use monitor::{
    CHART, CHART_BASE, CHART_DOT, CHART_LINE, CHART_SCALE, CORES, Columns, METER, MONITOR_PAD,
    MONITOR_RADIUS, MonitorLine, columns,
};
pub use notices::{
    BODY_LINES, CALENDAR, CENTER_HEAD, CenterPlace, GROUP_HEAD, NOTICE_BUTTONS, NOTICE_GAP,
    NOTICE_HEAD, NOTICE_ICON, NOTICE_LINE, NOTICE_PAD, NOTICE_RADIUS, NOTICE_SPACE, NOTICE_TITLE,
    NoticeShape, PILE_INSET, PILE_STEP, PILES, calendar_top, center_content, row_height,
};
pub use spaces::{SPACE_RADIUS, SPACES_LABEL, SPACES_RADIUS, Spaces, Visible, miniature, snapped};

/// Alto de la franja que la barra de menús reserva en lo alto de la pantalla.
pub const BAR_HEIGHT: f32 = BAR_TOP + BAR_CAPSULE;
/// La cápsula de la barra: aire con lo alto y con los lados de la pantalla, y su alto.
const BAR_TOP: f32 = 6.0;
const BAR_SIDE: f32 = 8.0;
const BAR_CAPSULE: f32 = 28.0;
/// Aire dentro de la cápsula, a cada lado: deja el resalte de un elemento concéntrico con ella.
pub const BAR_PAD: f32 = 3.0;
/// Lado de una celda de la rejilla del panel y separación entre celdas.
pub const CELL: f32 = 72.0;
pub const GAP: f32 = 12.0;
pub const COLUMNS: u8 = 4;
pub const ROWS: u8 = 5;
/// Radio de las piezas grandes y de los controles de más de una fila.
pub const SHEET_RADIUS: f32 = 26.0;
pub const MODULE_RADIUS: f32 = 24.0;
/// Diámetro del interruptor que va junto a un rótulo.
pub const TOGGLE: f32 = 46.0;

pub const SPOTLIGHT_FIELD: f32 = 56.0;
pub const SPOTLIGHT_ROW: f32 = 46.0;
/// Filas de resultados que caben, como mucho.
pub const SPOTLIGHT_ROWS: usize = 6;
const SPOTLIGHT_WIDTH: f32 = 640.0;
const SPOTLIGHT_FOOT: f32 = 10.0;

/// Tirador de un deslizador: ancho y alto.
pub const KNOB: (f32, f32) = (28.0, 18.0);
/// Dentro de un deslizador: aire a cada lado, tamaño del icono y hueco entre icono y pista.
pub const SLIDER_INSET: f32 = 24.0;
pub const SLIDER_GLYPH: f32 = 16.0;
pub const SLIDER_GAP: f32 = 10.0;

/// Hueco entre la barra y lo que cuelga de ella.
const PANEL_GAP: f32 = 6.0;
/// Aire entre los controles del panel y lo que tienen alrededor: la barra y el borde.
const PANEL_INSET: f32 = 10.0;
/// El fondo desenfocado de un grupo de controles: lo que sobresale de ellos por cada lado y su
/// radio, el de una cápsula más eso, para que las esquinas sean concéntricas. Sobresale menos de
/// lo que tarda en fundirse (`Haze::feather`): al llegar a los controles aún va ganando cuerpo,
/// y no hay un borde que seguir con la vista.
pub const HAZE_PAD: f32 = 56.0;
pub const HAZE_RADIUS: f32 = CELL / 2.0 + HAZE_PAD;
/// El menú del sistema: ancho, radio y aire por dentro.
const MENU_WIDTH: f32 = 264.0;
pub const MENU_RADIUS: f32 = 14.0;
pub const MENU_PAD: f32 = 6.0;
/// En la demostración: aire del buscador con los bordes y con las piezas de los lados.
const ROOM: f32 = 48.0;

/// Un renglón del menú del sistema. De ellos sale el alto del menú.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuLine {
    /// Quién es el sistema: logotipo, nombre y núcleo.
    Header,
    /// Título de un grupo.
    Heading,
    /// Algo que se elige.
    Choice,
    /// Un aviso, de hasta dos líneas.
    Notice,
    Separator,
}

impl MenuLine {
    pub const fn height(self) -> f32 {
        match self {
            Self::Header => 46.0,
            Self::Heading => 22.0,
            Self::Choice => 26.0,
            Self::Notice => 34.0,
            Self::Separator => 9.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub fn intersects(&self, other: &Rect) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    pub fn contains(&self, other: &Rect) -> bool {
        self.x <= other.x
            && self.y <= other.y
            && other.right() <= self.right()
            && other.bottom() <= self.bottom()
    }

    pub fn holds(&self, x: f32, y: f32) -> bool {
        self.x <= x && x < self.right() && self.y <= y && y < self.bottom()
    }

    /// El mismo rectángulo con `by` px más por cada lado.
    pub fn grown(&self, by: f32) -> Rect {
        Rect {
            x: self.x - by,
            y: self.y - by,
            width: self.width + 2.0 * by,
            height: self.height + 2.0 * by,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Control {
    Wifi,
    Bluetooth,
    NowPlaying,
    /// «No molestar»: los avisos se guardan sin asomar.
    Quiet,
    DarkMode,
    Capture,
    /// Dictar en la ventana activa y grabar una reunión: los dos los hace Hex.
    Dictation,
    Meeting,
    Sound,
}

/// Qué celdas de la rejilla ocupa un control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub control: Control,
    pub column: u8,
    pub row: u8,
    pub columns: u8,
    pub rows: u8,
}

impl Slot {
    /// Los controles de una fila son cápsulas; los más altos, rectángulos redondeados.
    pub fn radius(&self) -> f32 {
        if self.rows == 1 {
            CELL / 2.0
        } else {
            MODULE_RADIUS
        }
    }

    /// Los de una sola celda son botones redondos: no les cabe rótulo, solo su icono.
    pub fn is_round(&self) -> bool {
        self.columns == 1 && self.rows == 1
    }
}

const fn slot(control: Control, column: u8, row: u8, columns: u8, rows: u8) -> Slot {
    Slot {
        control,
        column,
        row,
        columns,
        rows,
    }
}

/// Solo van los controles que hacen algo de verdad en el equipo.
pub const SLOTS: [Slot; 9] = [
    slot(Control::Wifi, 0, 0, 2, 1),
    slot(Control::Bluetooth, 2, 0, 2, 1),
    slot(Control::NowPlaying, 0, 1, 2, 2),
    slot(Control::Quiet, 2, 1, 2, 1),
    slot(Control::DarkMode, 2, 2, 1, 1),
    slot(Control::Capture, 3, 2, 1, 1),
    slot(Control::Dictation, 0, 3, 2, 1),
    slot(Control::Meeting, 2, 3, 2, 1),
    slot(Control::Sound, 0, 4, 4, 1),
];

/// La pista de un deslizador, en px de pantalla.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    pub x: f32,
    pub width: f32,
}

impl Track {
    /// La pista de un deslizador que ocupa `rect`: a la derecha de su icono.
    pub fn of(rect: Rect) -> Self {
        let lead = SLIDER_INSET + SLIDER_GLYPH + SLIDER_GAP;
        Self {
            x: rect.x + lead,
            width: rect.width - lead - SLIDER_INSET,
        }
    }

    /// Recorrido del tirador: de un extremo de la pista al otro, sin salirse.
    fn travel(&self) -> f32 {
        (self.width - KNOB.0).max(1.0)
    }

    /// Valor, de 0 a 1, que deja el centro del tirador bajo el puntero en `x`.
    pub fn value_at(&self, x: f32) -> f32 {
        ((x - self.x - KNOB.0 / 2.0) / self.travel()).clamp(0.0, 1.0)
    }

    /// Dónde empieza el tirador para `value`, medido desde el principio de la pista.
    pub fn knob_offset(&self, value: f32) -> f32 {
        self.travel() * value.clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub stage: Rect,
    /// La franja de la barra de menús: de lado a lado, arriba.
    pub bar: Rect,
    /// La cápsula de la barra: donde van sus elementos y, si lleva fondo, su cristal.
    pub capsule: Rect,
    /// El fondo desenfocado del panel de control: rodea los controles. Puede salirse de la
    /// pantalla y meterse bajo la barra; lo que no cabe se recorta.
    pub haze: Rect,
    /// Zona de los controles: bajo la barra, a la derecha, como en macOS.
    pub panel: Rect,
    pub controls: [(Slot, Rect); SLOTS.len()],
    /// El buscador sin resultados: solo el campo. Ver [`Layout::spotlight`].
    search: Rect,
    /// La esquina de la que cuelga el menú del sistema: bajo el logotipo. Ver [`Layout::menu`].
    menu: (f32, f32),
    /// Entre qué dos x cabe la vista de los espacios y lo más ancha que puede ser una de sus
    /// miniaturas. Ver [`Layout::spaces`].
    spaces_room: (f32, f32),
    space_width: f32,
}

fn span(cells: u8) -> f32 {
    f32::from(cells) * CELL + f32::from(cells.saturating_sub(1)) * GAP
}

pub fn layout(width: f32, height: f32) -> Layout {
    let bar = Rect {
        x: 0.0,
        y: 0.0,
        width,
        height: BAR_HEIGHT,
    };
    let capsule = Rect {
        x: BAR_SIDE,
        y: BAR_TOP,
        width: width - 2.0 * BAR_SIDE,
        height: BAR_CAPSULE,
    };
    let hang = BAR_HEIGHT + PANEL_GAP;
    let panel = Rect {
        x: (capsule.right() - PANEL_INSET - span(COLUMNS)).round(),
        y: hang + PANEL_INSET,
        width: span(COLUMNS),
        height: span(ROWS),
    };
    let haze = Rect {
        x: panel.x - HAZE_PAD,
        y: panel.y - HAZE_PAD,
        width: panel.width + 2.0 * HAZE_PAD,
        height: panel.height + 2.0 * HAZE_PAD,
    };
    let controls = SLOTS.map(|slot| {
        let rect = Rect {
            x: panel.x + f32::from(slot.column) * (CELL + GAP),
            y: panel.y + f32::from(slot.row) * (CELL + GAP),
            width: span(slot.columns),
            height: span(slot.rows),
        };
        (slot, rect)
    });
    let search_width = SPOTLIGHT_WIDTH.min(width - 2.0 * ROOM).max(CELL);
    let search = Rect {
        x: ((width - search_width) / 2.0).round(),
        y: (height * 0.20).round(),
        width: search_width,
        height: SPOTLIGHT_FIELD,
    };
    Layout {
        stage: Rect {
            x: 0.0,
            y: 0.0,
            width,
            height,
        },
        bar,
        capsule,
        haze,
        panel,
        controls,
        search,
        menu: (capsule.x, hang),
        spaces_room: (ROOM, width - ROOM),
        space_width: spaces::SPACE_WIDTH,
    }
}

impl Layout {
    /// El buscador con `rows` filas de resultados. Crece hacia abajo.
    pub fn spotlight(&self, rows: usize) -> Rect {
        let rows = rows.min(SPOTLIGHT_ROWS);
        let results = if rows == 0 {
            0.0
        } else {
            SPOTLIGHT_ROW * rows as f32 + SPOTLIGHT_FOOT
        };
        Rect {
            height: SPOTLIGHT_FIELD + results,
            ..self.search
        }
    }

    /// El menú del sistema con esos renglones: cuelga del logotipo y crece hacia abajo.
    pub fn menu(&self, lines: &[MenuLine]) -> Rect {
        let rows: f32 = lines.iter().map(|line| line.height()).sum();
        Rect {
            x: self.menu.0,
            y: self.menu.1,
            width: MENU_WIDTH,
            height: 2.0 * MENU_PAD + rows,
        }
    }

    pub fn rect_of(&self, control: Control) -> Rect {
        self.controls
            .iter()
            .find(|(slot, _)| slot.control == control)
            .map_or(self.panel, |(_, rect)| *rect)
    }

    /// La pista del deslizador de volumen.
    pub fn sound_track(&self) -> Track {
        Track::of(self.rect_of(Control::Sound))
    }

    /// La disposición de la ventana de demostración, que enseña todas las piezas a la vez: el
    /// buscador se estrecha lo que haga falta para caber entre el menú y el panel.
    pub fn staged(mut self) -> Self {
        let left = self.menu.0 + MENU_WIDTH + ROOM;
        let right = self.panel.x - ROOM;
        let width = SPOTLIGHT_WIDTH.min(right - left).max(CELL);
        self.search.x = ((self.stage.width - width) / 2.0)
            .min(right - width)
            .max(left)
            .round();
        self.search.width = width;
        // La vista de los espacios cabe entre el menú y el panel, y por encima del buscador.
        self.spaces_room = (left - ROOM / 2.0, right + ROOM / 2.0);
        self.space_width = spaces::widest_above(self.search.y, self.stage);
        self
    }
}
