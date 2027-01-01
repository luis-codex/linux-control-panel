//! Puertos en memoria. Los usan los tests, las capturas y el modo de demostración: se comportan
//! como los servicios de verdad, pero no tocan el sistema.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use image::RgbImage;

use super::clock::{ClockPort, Moment};
use super::color_scheme::ColorSchemePort;
use super::desktop::DesktopPort;
use super::launcher::{AppCatalog, AppEntry};
use super::media::{MediaPort, NowPlaying, Transport};
use super::power::{PowerAction, PowerPort};
use super::radio::{Radio, RadioPort};
use super::settings::{Settings, SettingsError, SettingsStore};
use super::shared::service::{Changed, ServiceError, Watch};
use super::sound::{Level, Sound, SoundPort};
use super::theme::Appearance;

pub mod demo;
mod lists;
mod notices;
mod previews;
mod screen;
mod vitals;
mod voice;
mod workspaces;

pub use lists::{MemoryDevices, MemoryNetworks, MemoryRoutes};
pub use notices::{MemoryNotifications, Reply};
pub use previews::{MemoryPreviews, picture};
pub use screen::{MemoryRecorder, MemoryScreen};
pub use vitals::MemoryVitals;
pub use voice::MemoryVoice;
pub use workspaces::MemoryWorkspaces;

/// Un candado envenenado solo dice que otro hilo falló con él cogido: el dato sigue ahí.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Quién quiere enterarse de los cambios de un servicio en memoria.
#[derive(Default)]
struct Watchers(Mutex<Vec<Changed>>);

impl Watchers {
    fn add(&self, changed: Changed) -> Watch {
        locked(&self.0).push(changed);
        Watch::idle()
    }

    fn tell(&self) {
        let watchers = locked(&self.0).clone();
        for changed in watchers {
            changed();
        }
    }
}

pub struct MemorySound {
    sound: Mutex<Sound>,
    watchers: Watchers,
}

impl MemorySound {
    pub fn new(sound: Sound) -> Self {
        Self {
            sound: Mutex::new(sound),
            watchers: Watchers::default(),
        }
    }
}

impl SoundPort for MemorySound {
    fn read(&self) -> Result<Sound, ServiceError> {
        Ok(*locked(&self.sound))
    }

    fn set_level(&self, level: Level) -> Result<(), ServiceError> {
        locked(&self.sound).level = level;
        self.watchers.tell();
        Ok(())
    }

    fn set_muted(&self, muted: bool) -> Result<(), ServiceError> {
        locked(&self.sound).muted = muted;
        self.watchers.tell();
        Ok(())
    }

    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError> {
        Ok(self.watchers.add(changed))
    }
}

/// Una radio que, encendida, se enlaza a lo último a lo que estuvo enlazada.
pub struct MemoryRadio {
    radio: Mutex<Radio>,
    link: Mutex<Option<String>>,
    watchers: Watchers,
}

impl MemoryRadio {
    pub fn new(radio: Radio) -> Self {
        let link = match &radio {
            Radio::On { link } => link.clone(),
            Radio::Off | Radio::Unavailable => None,
        };
        Self {
            radio: Mutex::new(radio),
            link: Mutex::new(link),
            watchers: Watchers::default(),
        }
    }

    /// La enlaza a `link`, o la deja sin enlace: es lo que pasa al entrar en una red o al
    /// conectar un dispositivo. Apagada, solo lo recuerda para cuando se encienda.
    pub fn link_to(&self, link: Option<String>) {
        *locked(&self.link) = link.clone();
        {
            let mut radio = locked(&self.radio);
            if radio.is_on() {
                *radio = Radio::On { link };
            }
        }
        self.watchers.tell();
    }
}

impl RadioPort for MemoryRadio {
    fn read(&self) -> Result<Radio, ServiceError> {
        Ok(locked(&self.radio).clone())
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), ServiceError> {
        {
            let mut radio = locked(&self.radio);
            if !radio.is_available() {
                return Ok(());
            }
            *radio = if enabled {
                Radio::On {
                    link: locked(&self.link).clone(),
                }
            } else {
                Radio::Off
            };
        }
        self.watchers.tell();
        Ok(())
    }

    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError> {
        Ok(self.watchers.add(changed))
    }
}

pub struct MemoryMedia {
    playing: Mutex<Option<NowPlaying>>,
    sent: Mutex<Vec<Transport>>,
    watchers: Watchers,
}

impl MemoryMedia {
    pub fn new(playing: Option<NowPlaying>) -> Self {
        Self {
            playing: Mutex::new(playing),
            sent: Mutex::new(Vec::new()),
            watchers: Watchers::default(),
        }
    }

    /// Las órdenes que ha recibido, en orden.
    pub fn sent(&self) -> Vec<Transport> {
        locked(&self.sent).clone()
    }
}

impl MediaPort for MemoryMedia {
    fn read(&self) -> Result<Option<NowPlaying>, ServiceError> {
        Ok(locked(&self.playing).clone())
    }

    fn send(&self, action: Transport) -> Result<(), ServiceError> {
        locked(&self.sent).push(action);
        if action == Transport::PlayPause
            && let Some(track) = locked(&self.playing).as_mut()
        {
            track.playing = !track.playing;
        }
        self.watchers.tell();
        Ok(())
    }

    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError> {
        Ok(self.watchers.add(changed))
    }
}

pub struct MemoryColorScheme {
    appearance: Mutex<Appearance>,
    watchers: Watchers,
}

impl MemoryColorScheme {
    pub fn new(appearance: Appearance) -> Self {
        Self {
            appearance: Mutex::new(appearance),
            watchers: Watchers::default(),
        }
    }
}

impl ColorSchemePort for MemoryColorScheme {
    fn read(&self) -> Result<Appearance, ServiceError> {
        Ok(*locked(&self.appearance))
    }

    fn set(&self, appearance: Appearance) -> Result<(), ServiceError> {
        *locked(&self.appearance) = appearance;
        self.watchers.tell();
        Ok(())
    }

    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError> {
        Ok(self.watchers.add(changed))
    }
}

/// Un programa que se pidió lanzar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launch {
    pub command: Vec<String>,
    pub in_terminal: bool,
}

pub struct MemoryDesktop {
    active: Mutex<Option<String>>,
    wallpaper: Option<Arc<RgbImage>>,
    launched: Mutex<Vec<Launch>>,
    watchers: Watchers,
}

impl MemoryDesktop {
    pub fn new(active: Option<&str>, wallpaper: Option<Arc<RgbImage>>) -> Self {
        Self {
            active: Mutex::new(active.map(str::to_string)),
            wallpaper,
            launched: Mutex::new(Vec::new()),
            watchers: Watchers::default(),
        }
    }

    /// Pasa a primer plano una ventana de clase `class`, o ninguna.
    pub fn focus(&self, class: Option<&str>) {
        *locked(&self.active) = class.map(str::to_string);
        self.watchers.tell();
    }

    pub fn launched(&self) -> Vec<Launch> {
        locked(&self.launched).clone()
    }
}

impl DesktopPort for MemoryDesktop {
    fn active_window(&self) -> Result<Option<String>, ServiceError> {
        Ok(locked(&self.active).clone())
    }

    fn wallpaper(&self) -> Result<Option<Arc<RgbImage>>, ServiceError> {
        Ok(self.wallpaper.clone())
    }

    fn launch(&self, command: &[String], in_terminal: bool) -> Result<(), ServiceError> {
        locked(&self.launched).push(Launch {
            command: command.to_vec(),
            in_terminal,
        });
        Ok(())
    }

    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError> {
        Ok(self.watchers.add(changed))
    }
}

pub struct MemoryCatalog(pub Vec<AppEntry>);

impl AppCatalog for MemoryCatalog {
    fn apps(&self) -> Result<Vec<AppEntry>, ServiceError> {
        Ok(self.0.clone())
    }
}

/// Un reloj parado.
pub struct FixedClock(pub Moment);

impl ClockPort for FixedClock {
    fn now(&self) -> Moment {
        self.0
    }
}

/// Ajustes que duran lo que dura el proceso.
pub struct MemorySettings(Mutex<Settings>);

impl MemorySettings {
    pub fn new(settings: Settings) -> Self {
        Self(Mutex::new(settings))
    }
}

impl SettingsStore for MemorySettings {
    fn load(&self) -> Result<Settings, SettingsError> {
        Ok(*locked(&self.0))
    }

    fn save(&self, settings: Settings) -> Result<(), SettingsError> {
        *locked(&self.0) = settings;
        Ok(())
    }

    fn persists(&self) -> bool {
        false
    }
}

/// Un equipo que no se apaga: apunta lo que se le pidió.
#[derive(Default)]
pub struct MemoryPower(Mutex<Vec<PowerAction>>);

impl MemoryPower {
    /// Lo pedido hasta ahora, en orden.
    pub fn done(&self) -> Vec<PowerAction> {
        locked(&self.0).clone()
    }
}

impl PowerPort for MemoryPower {
    fn run(&self, action: PowerAction) -> Result<(), ServiceError> {
        locked(&self.0).push(action);
        Ok(())
    }
}
