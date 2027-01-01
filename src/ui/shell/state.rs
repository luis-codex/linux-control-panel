//! Lo que el escritorio sabe del sistema y cómo se pone al día. Aquí no hay nada de GPUI.

use std::sync::Arc;

use image::RgbImage;

use crate::domain::audio::{Routes, RoutesPort};
use crate::domain::clock::{ClockPort, Moment};
use crate::domain::color_scheme::ColorSchemePort;
use crate::domain::desktop::DesktopPort;
use crate::domain::devices::{Device, DevicesPort};
use crate::domain::launcher::{self, AppCatalog, AppEntry};
use crate::domain::media::{MediaPort, NowPlaying};
use crate::domain::memory::{
    FixedClock, MemoryCatalog, MemoryColorScheme, MemoryDesktop, MemoryDevices, MemoryMedia,
    MemoryNetworks, MemoryNotifications, MemoryPower, MemoryPreviews, MemoryRadio, MemoryRecorder,
    MemoryRoutes, MemoryScreen, MemorySettings, MemorySound, MemoryVitals, MemoryVoice,
    MemoryWorkspaces, demo,
};
use crate::domain::networks::{Network, NetworksPort};
use crate::domain::notifications::{Center, Event, Notice, NotificationsPort};
use crate::domain::power::PowerPort;
use crate::domain::previews::PreviewsPort;
use crate::domain::radio::{Radio, RadioPort};
use crate::domain::screen::{RecorderPort, ScreenPort};
use crate::domain::settings::{Settings, SettingsStore};
use crate::domain::shared::service::ServiceError;
use crate::domain::sound::{Sound, SoundPort};
use crate::domain::system::System;
use crate::domain::theme::Appearance;
use crate::domain::vitals::{Vitals, VitalsPort};
use crate::domain::voice::{Voice, VoicePort};
use crate::domain::wallpaper;
use crate::domain::workspaces::{Workspaces, WorkspacesPort};

#[cfg(test)]
mod tests;

/// Tamaño del fondo de repuesto, cuando el escritorio no dice cuál tiene.
const SPARE_WALLPAPER: (u32, u32) = (1920, 1080);

/// Los servicios del sistema que usa el escritorio.
#[derive(Clone)]
pub struct Services {
    pub sound: Arc<dyn SoundPort>,
    pub wifi: Arc<dyn RadioPort>,
    pub bluetooth: Arc<dyn RadioPort>,
    pub media: Arc<dyn MediaPort>,
    pub color_scheme: Arc<dyn ColorSchemePort>,
    pub screen: Arc<dyn ScreenPort>,
    /// La grabación de la pantalla.
    pub recorder: Arc<dyn RecorderPort>,
    pub desktop: Arc<dyn DesktopPort>,
    pub apps: Arc<dyn AppCatalog>,
    pub clock: Arc<dyn ClockPort>,
    pub settings: Arc<dyn SettingsStore>,
    pub power: Arc<dyn PowerPort>,
    pub workspaces: Arc<dyn WorkspacesPort>,
    /// Las imágenes de las ventanas, para la vista de los espacios.
    pub previews: Arc<dyn PreviewsPort>,
    /// Lo que se administra desde el detalle de un control: redes, dispositivos y audio.
    pub networks: Arc<dyn NetworksPort>,
    pub devices: Arc<dyn DevicesPort>,
    pub routes: Arc<dyn RoutesPort>,
    /// Los avisos de las aplicaciones.
    pub notifications: Arc<dyn NotificationsPort>,
    /// Cuánto trabaja el equipo y cuánta memoria y disco le quedan, para el monitor de la barra.
    pub vitals: Arc<dyn VitalsPort>,
    /// Hex: dicta en la ventana activa y graba reuniones para pasarlas a texto.
    pub voice: Arc<dyn VoicePort>,
    /// Quién es el sistema operativo. No cambia mientras dura la sesión: se lee una vez.
    pub system: System,
}

impl Services {
    /// Servicios en memoria con los datos de demostración: no tocan el sistema.
    pub fn demo(wallpaper: Arc<RgbImage>, settings: Settings, appearance: Appearance) -> Self {
        let wifi = Arc::new(MemoryRadio::new(demo::wifi()));
        let bluetooth = Arc::new(MemoryRadio::new(demo::bluetooth()));
        Self {
            sound: Arc::new(MemorySound::new(demo::sound())),
            networks: Arc::new(MemoryNetworks::new(demo::networks(), wifi.clone())),
            devices: Arc::new(MemoryDevices::new(demo::devices(), bluetooth.clone())),
            routes: Arc::new(MemoryRoutes::new(demo::routes())),
            notifications: Arc::new(MemoryNotifications::new(demo::notices())),
            wifi,
            bluetooth,
            media: Arc::new(MemoryMedia::new(Some(demo::now_playing()))),
            color_scheme: Arc::new(MemoryColorScheme::new(appearance)),
            screen: Arc::new(MemoryScreen::new(None)),
            // La demostración no graba nada: solo hace como que sí.
            recorder: Arc::new(MemoryRecorder::new(true)),
            desktop: Arc::new(MemoryDesktop::new(
                Some(demo::ACTIVE_WINDOW),
                Some(wallpaper),
            )),
            apps: Arc::new(MemoryCatalog(demo::apps())),
            clock: Arc::new(FixedClock(demo::moment())),
            settings: Arc::new(MemorySettings::new(settings)),
            // La demostración no apaga ni reinicia nada.
            power: Arc::new(MemoryPower::default()),
            workspaces: Arc::new(MemoryWorkspaces::new(demo::workspaces())),
            previews: Arc::new(MemoryPreviews::default()),
            vitals: Arc::new(MemoryVitals::remembering(demo::vitals(), demo::history())),
            // La demostración no dicta ni graba nada: solo hace como que sí.
            voice: Arc::new(MemoryVoice::new(demo::voice())),
            system: demo::system(),
        }
    }
}

/// Algo del sistema que pudo cambiar y hay que volver a leer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Sound,
    Wifi,
    Bluetooth,
    Media,
    ColorScheme,
    ActiveWindow,
    Apps,
    Wallpaper,
    Workspaces,
    Networks,
    Devices,
    Routes,
    /// Llegó algo al servicio de notificaciones.
    Notifications,
}

impl Signal {
    pub const ALL: [Self; 13] = [
        Self::Sound,
        Self::Wifi,
        Self::Bluetooth,
        Self::Media,
        Self::ColorScheme,
        Self::ActiveWindow,
        Self::Apps,
        Self::Wallpaper,
        Self::Workspaces,
        Self::Networks,
        Self::Devices,
        Self::Routes,
        Self::Notifications,
    ];

    /// Si solo se lee cuando hace falta: al arrancar no, que nadie lo está mirando. Los avisos
    /// tampoco: lo que ya esperaba se guarda aparte, sin asomar.
    pub fn is_on_demand(self) -> bool {
        matches!(
            self,
            Self::Wallpaper | Self::Networks | Self::Devices | Self::Routes | Self::Notifications
        )
    }
}

/// Lo que se leyó de un servicio.
pub enum News {
    Sound(Sound),
    Wifi(Radio),
    Bluetooth(Radio),
    Media(Option<NowPlaying>),
    Appearance(Appearance),
    ActiveWindow(Option<String>),
    Apps(Vec<AppEntry>),
    /// `None`: el escritorio no dice qué fondo tiene; se sigue con el que había.
    Wallpaper(Option<Arc<RgbImage>>),
    Workspaces(Workspaces),
    Networks(Vec<Network>),
    Devices(Vec<Device>),
    Routes(Routes),
    /// Lo que llegó al servicio de notificaciones. No se anota sin más: cada aviso trae cosas
    /// que hacer (asomar, contestar a su aplicación) y de eso se ocupa el escritorio.
    Notices(Vec<Event>),
}

/// Lee del sistema lo que `signal` dice que pudo cambiar. Puede tardar: lanza programas.
pub fn read(services: &Services, signal: Signal) -> Result<News, ServiceError> {
    Ok(match signal {
        Signal::Sound => News::Sound(services.sound.read()?),
        Signal::Wifi => News::Wifi(services.wifi.read()?),
        Signal::Bluetooth => News::Bluetooth(services.bluetooth.read()?),
        Signal::Media => News::Media(services.media.read()?),
        Signal::ColorScheme => News::Appearance(services.color_scheme.read()?),
        Signal::ActiveWindow => News::ActiveWindow(services.desktop.active_window()?),
        Signal::Apps => News::Apps(services.apps.apps()?),
        Signal::Wallpaper => News::Wallpaper(services.desktop.wallpaper()?),
        Signal::Workspaces => News::Workspaces(services.workspaces.read()?),
        Signal::Networks => News::Networks(services.networks.list()?),
        Signal::Devices => News::Devices(services.devices.list()?),
        Signal::Routes => News::Routes(services.routes.read()?),
        Signal::Notifications => News::Notices(services.notifications.take()),
    })
}

/// Qué se enseña de un servicio que no contesta. `None`: lo último que se supo.
pub fn silence(signal: Signal) -> Option<News> {
    match signal {
        Signal::Wifi => Some(News::Wifi(Radio::Unavailable)),
        Signal::Bluetooth => Some(News::Bluetooth(Radio::Unavailable)),
        Signal::Media => Some(News::Media(None)),
        Signal::ActiveWindow => Some(News::ActiveWindow(None)),
        // Sin espacios que enseñar, la barra no lleva su indicador.
        Signal::Workspaces => Some(News::Workspaces(Workspaces::default())),
        // Una lista que no se puede leer se enseña vacía, no con lo de la última vez.
        Signal::Networks => Some(News::Networks(Vec::new())),
        Signal::Devices => Some(News::Devices(Vec::new())),
        Signal::Routes => Some(News::Routes(Routes::default())),
        Signal::Sound
        | Signal::ColorScheme
        | Signal::Apps
        | Signal::Wallpaper
        | Signal::Notifications => None,
    }
}

#[derive(Clone)]
pub struct State {
    pub system: System,
    pub settings: Settings,
    pub appearance: Appearance,
    pub sound: Sound,
    pub wifi: Radio,
    pub bluetooth: Radio,
    pub media: Option<NowPlaying>,
    /// Clase de la ventana en primer plano.
    pub active_class: Option<String>,
    pub apps: Vec<AppEntry>,
    pub wallpaper: Arc<RgbImage>,
    /// El mismo fondo en pequeño: de él salen las miniaturas de los espacios.
    pub wallpaper_small: Arc<RgbImage>,
    pub moment: Moment,
    pub workspaces: Workspaces,
    /// Lo que enseña el detalle de un control. Se lee al abrirlo.
    pub networks: Vec<Network>,
    pub devices: Vec<Device>,
    pub routes: Routes,
    /// Los avisos guardados y los que asoman bajo la barra.
    pub center: Center,
    /// Lo último que se supo del equipo. Lo mira el escritorio cada poco, mientras la barra
    /// lleve su monitor: hasta la primera vez, nada.
    pub vitals: Vitals,
    /// Lo último que se supo de Hex. Se le pregunta cada poco, sin parar la interfaz: hasta que
    /// contesta por primera vez se le da por no instalado.
    pub voice: Voice,
    /// Lo que se intentó leer y no contestó: de ello se enseña lo último que se supo, o lo de
    /// fábrica.
    unread: Vec<Signal>,
}

impl State {
    /// Lee todo del sistema. Lo que no se pudo leer queda en su valor de fábrica y se cuenta en
    /// la lista de problemas.
    pub fn read(services: &Services) -> (Self, Vec<String>) {
        let mut problems = Vec::new();
        let settings = services.settings.load().unwrap_or_else(|error| {
            problems.push(error.to_string());
            Settings::default()
        });
        let wallpaper = services.desktop.wallpaper().unwrap_or_else(|error| {
            problems.push(error.to_string());
            None
        });
        let wallpaper = wallpaper.unwrap_or_else(|| {
            Arc::new(wallpaper::generated(SPARE_WALLPAPER.0, SPARE_WALLPAPER.1))
        });
        let mut state = Self {
            system: services.system.clone(),
            settings,
            appearance: Appearance::default(),
            sound: Sound::default(),
            wifi: Radio::Unavailable,
            bluetooth: Radio::Unavailable,
            media: None,
            active_class: None,
            apps: Vec::new(),
            wallpaper_small: Arc::new(wallpaper::small(&wallpaper)),
            wallpaper,
            moment: services.clock.now(),
            workspaces: Workspaces::default(),
            networks: Vec::new(),
            devices: Vec::new(),
            routes: Routes::default(),
            center: Center::default(),
            vitals: Vitals::default(),
            voice: Voice::default(),
            unread: Vec::new(),
        };
        // Lo que ya esperaba al arrancar va derecho al centro, sin asomar, lo último arriba.
        let waiting = services.notifications.take().into_iter().rev();
        state.center = Center::holding(
            waiting
                .filter_map(|event| match event {
                    Event::Posted { id, message } => Some(Notice {
                        id,
                        arrived: state.moment,
                        message,
                    }),
                    Event::Withdrawn(_) => None,
                })
                .collect(),
        );
        for signal in Signal::ALL {
            if signal.is_on_demand() {
                continue;
            }
            match read(services, signal) {
                Ok(news) => {
                    state.apply(news);
                }
                Err(error) => {
                    problems.push(error.to_string());
                    state.unread.push(signal);
                }
            }
        }
        (state, problems)
    }

    /// Anota lo leído. Dice si cambió algo.
    pub fn apply(&mut self, news: News) -> bool {
        fn set<T: PartialEq>(slot: &mut T, value: T) -> bool {
            let changed = *slot != value;
            *slot = value;
            changed
        }
        match news {
            News::Sound(sound) => set(&mut self.sound, sound),
            News::Wifi(radio) => set(&mut self.wifi, radio),
            News::Bluetooth(radio) => set(&mut self.bluetooth, radio),
            News::Media(media) => set(&mut self.media, media),
            News::Appearance(appearance) => set(&mut self.appearance, appearance),
            News::ActiveWindow(class) => set(&mut self.active_class, class),
            News::Apps(apps) => set(&mut self.apps, apps),
            News::Wallpaper(Some(image)) if !Arc::ptr_eq(&image, &self.wallpaper) => {
                self.wallpaper_small = Arc::new(wallpaper::small(&image));
                self.wallpaper = image;
                true
            }
            News::Wallpaper(_) => false,
            News::Workspaces(spaces) => set(&mut self.workspaces, spaces),
            News::Networks(networks) => set(&mut self.networks, networks),
            News::Devices(devices) => set(&mut self.devices, devices),
            News::Routes(routes) => set(&mut self.routes, routes),
            // De los avisos se ocupa el escritorio: ver `News::Notices`.
            News::Notices(_) => false,
        }
    }

    /// Apunta si lo de `signal` se acaba de poder leer. Dice si antes no se sabía: entonces lo
    /// leído no es un cambio, es la primera noticia.
    pub fn heard(&mut self, signal: Signal, read: bool) -> bool {
        let unknown = self.unread.contains(&signal);
        self.unread.retain(|missing| *missing != signal);
        if !read {
            self.unread.push(signal);
        }
        unknown
    }

    /// Nombre de la aplicación en primer plano, para la barra.
    pub fn active_app(&self) -> Option<String> {
        self.active_class
            .as_deref()
            .map(|class| launcher::app_name(&self.apps, class))
    }
}
