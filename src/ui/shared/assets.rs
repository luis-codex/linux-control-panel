//! Los iconos, dentro del binario. Los de trazo son de Lucide (licencia ISC, ver
//! `assets/icons/LICENSE-LUCIDE`); los rellenos de la barra y sus variantes son dibujos propios.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Wifi,
    /// El mismo dibujo con menos rayas encendidas: una red con señal regular y con poca.
    WifiFair,
    WifiWeak,
    WifiOff,
    Bluetooth,
    BluetoothOff,
    SunMoon,
    Camera,
    Volume,
    VolumeLow,
    VolumeOff,
    /// El altavoz solo, sin ondas: el extremo bajo de una pista de volumen.
    VolumeNone,
    Search,
    Play,
    Pause,
    SkipBack,
    SkipForward,
    AppWindow,
    Globe,
    Calculator,
    Music,
    Hexagon,
    Settings2,
    Power,
    Check,
    /// La vista de los espacios de trabajo: una fila de pantallas sobre la que está delante.
    Spaces,
    ChevronLeft,
    ChevronRight,
    ChevronDown,
    Lock,
    Headphones,
    Monitor,
    Mic,
    /// Una reunión: la que Hex graba y pasa a texto.
    Users,
    Keyboard,
    Mouse,
    Smartphone,
    Laptop,
    Gamepad,
    /// Un aviso de una aplicación de la que no se encontró icono.
    Bell,
    /// No molestar: una luna, rellena como los iconos de la barra.
    Moon,
    X,
    /// Una zona de la pantalla.
    SquareDashed,
    /// Grabar la pantalla y grabar una zona: el mismo dibujo con el punto de grabar dentro.
    RecordScreen,
    RecordRegion,
    /// Dejar de grabar.
    CircleStop,
}

impl Icon {
    pub fn svg(self) -> &'static [u8] {
        match self {
            Self::Wifi => include_bytes!("../../../assets/icons/wifi.svg"),
            Self::WifiFair => include_bytes!("../../../assets/icons/wifi-fair.svg"),
            Self::WifiWeak => include_bytes!("../../../assets/icons/wifi-weak.svg"),
            Self::WifiOff => include_bytes!("../../../assets/icons/wifi-off.svg"),
            Self::Bluetooth => include_bytes!("../../../assets/icons/bluetooth.svg"),
            Self::BluetoothOff => include_bytes!("../../../assets/icons/bluetooth-off.svg"),
            Self::SunMoon => include_bytes!("../../../assets/icons/sun-moon.svg"),
            Self::Camera => include_bytes!("../../../assets/icons/camera.svg"),
            Self::Volume => include_bytes!("../../../assets/icons/volume-2.svg"),
            Self::VolumeLow => include_bytes!("../../../assets/icons/volume-1.svg"),
            Self::VolumeOff => include_bytes!("../../../assets/icons/volume-x.svg"),
            Self::VolumeNone => include_bytes!("../../../assets/icons/volume-0.svg"),
            Self::Search => include_bytes!("../../../assets/icons/search.svg"),
            Self::Play => include_bytes!("../../../assets/icons/play.svg"),
            Self::Pause => include_bytes!("../../../assets/icons/pause.svg"),
            Self::SkipBack => include_bytes!("../../../assets/icons/skip-back.svg"),
            Self::SkipForward => include_bytes!("../../../assets/icons/skip-forward.svg"),
            Self::AppWindow => include_bytes!("../../../assets/icons/app-window.svg"),
            Self::Globe => include_bytes!("../../../assets/icons/globe.svg"),
            Self::Calculator => include_bytes!("../../../assets/icons/calculator.svg"),
            Self::Music => include_bytes!("../../../assets/icons/music.svg"),
            Self::Hexagon => include_bytes!("../../../assets/icons/hexagon.svg"),
            Self::Settings2 => include_bytes!("../../../assets/icons/settings-2.svg"),
            Self::Power => include_bytes!("../../../assets/icons/power.svg"),
            Self::Check => include_bytes!("../../../assets/icons/check.svg"),
            Self::Spaces => include_bytes!("../../../assets/icons/spaces.svg"),
            Self::ChevronLeft => include_bytes!("../../../assets/icons/chevron-left.svg"),
            Self::ChevronRight => include_bytes!("../../../assets/icons/chevron-right.svg"),
            Self::ChevronDown => include_bytes!("../../../assets/icons/chevron-down.svg"),
            Self::Lock => include_bytes!("../../../assets/icons/lock.svg"),
            Self::Headphones => include_bytes!("../../../assets/icons/headphones.svg"),
            Self::Monitor => include_bytes!("../../../assets/icons/monitor.svg"),
            Self::Mic => include_bytes!("../../../assets/icons/mic.svg"),
            Self::Users => include_bytes!("../../../assets/icons/users.svg"),
            Self::Keyboard => include_bytes!("../../../assets/icons/keyboard.svg"),
            Self::Mouse => include_bytes!("../../../assets/icons/mouse.svg"),
            Self::Smartphone => include_bytes!("../../../assets/icons/smartphone.svg"),
            Self::Laptop => include_bytes!("../../../assets/icons/laptop.svg"),
            Self::Gamepad => include_bytes!("../../../assets/icons/gamepad-2.svg"),
            Self::Bell => include_bytes!("../../../assets/icons/bell.svg"),
            Self::Moon => include_bytes!("../../../assets/icons/moon.svg"),
            Self::X => include_bytes!("../../../assets/icons/x.svg"),
            Self::SquareDashed => include_bytes!("../../../assets/icons/square-dashed.svg"),
            Self::RecordScreen => include_bytes!("../../../assets/icons/record-screen.svg"),
            Self::RecordRegion => include_bytes!("../../../assets/icons/record-region.svg"),
            Self::CircleStop => include_bytes!("../../../assets/icons/circle-stop.svg"),
        }
    }
}
