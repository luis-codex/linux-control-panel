//! El detalle de un control del panel: lo que se puede administrar de él, en renglones. Las
//! redes, los dispositivos y las salidas de audio se enseñan todos igual; lo que se captura y se
//! graba va en botones.

use super::layout::Control;

/// Los controles que se abren para enseñar su detalle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Detail {
    Wifi,
    Bluetooth,
    Sound,
    /// Capturar la pantalla y grabarla.
    Capture,
}

impl Detail {
    pub const ALL: [Self; 4] = [Self::Wifi, Self::Bluetooth, Self::Sound, Self::Capture];

    /// El detalle de `control`, si lo tiene.
    pub fn of(control: Control) -> Option<Self> {
        match control {
            Control::Wifi => Some(Self::Wifi),
            Control::Bluetooth => Some(Self::Bluetooth),
            Control::Sound => Some(Self::Sound),
            Control::Capture => Some(Self::Capture),
            Control::NowPlaying
            | Control::Quiet
            | Control::DarkMode
            | Control::Dictation
            | Control::Meeting => None,
        }
    }

    /// El control del que sale.
    pub fn control(self) -> Control {
        match self {
            Self::Wifi => Control::Wifi,
            Self::Bluetooth => Control::Bluetooth,
            Self::Sound => Control::Sound,
            Self::Capture => Control::Capture,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Wifi => "Wi-Fi",
            Self::Bluetooth => "Bluetooth",
            Self::Sound => "Sonido",
            Self::Capture => "Captura",
        }
    }
}

/// El dibujo de un renglón: qué clase de cosa es.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Glyph {
    /// Una red con buena señal, con señal regular y con poca.
    Wifi,
    WifiFair,
    WifiWeak,
    Bluetooth,
    Headphones,
    Speaker,
    Display,
    Microphone,
    Keyboard,
    Mouse,
    Phone,
    Computer,
    Gamepad,
    /// Lo que se captura: la pantalla entera, una zona o una ventana.
    Screen,
    Region,
    Window,
    /// Grabar la pantalla entera o una zona, y dejar de grabar.
    Record,
    RecordRegion,
    Stop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Con qué se le pide al sistema: el nombre de la red, el dispositivo…
    pub id: String,
    pub glyph: Glyph,
    pub title: String,
    /// Segunda línea: su estado, si hay algo que decir.
    pub note: Option<String>,
    /// Es lo que está en uso: su dibujo va encendido.
    pub lit: bool,
    /// Pide contraseña.
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub heading: &'static str,
    pub rows: Vec<Row>,
    /// Si se pliega: `Some(true)`, con sus renglones a la vista; `Some(false)`, guardados, y
    /// `rows` va vacío. `None`: siempre a la vista.
    pub fold: Option<bool>,
}

/// Las secciones que tienen algo, en ese orden.
pub fn sections(groups: impl IntoIterator<Item = (&'static str, Vec<Row>)>) -> Vec<Section> {
    groups
        .into_iter()
        .filter(|(_, rows)| !rows.is_empty())
        .map(|(heading, rows)| Section {
            heading,
            rows,
            fold: None,
        })
        .collect()
}

/// Lo que se dice de un renglón al que se le acaba de pedir algo.
pub const WORKING: &str = "Conectando…";
