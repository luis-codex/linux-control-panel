use std::sync::Mutex;

use gpui::{Entity, TestAppContext};

use super::*;
use crate::domain::color_scheme::ColorSchemePort;
use crate::domain::media::Transport;
use crate::domain::memory::{
    FixedClock, Launch, MemoryCatalog, MemoryColorScheme, MemoryDesktop, MemoryDevices,
    MemoryMedia, MemoryNetworks, MemoryNotifications, MemoryPower, MemoryPreviews, MemoryRadio,
    MemoryRecorder, MemoryRoutes, MemoryScreen, MemorySettings, MemorySound, MemoryVitals,
    MemoryVoice, MemoryWorkspaces,
};
use crate::domain::panels::{DWELL, GRACE};
use crate::domain::power::{ARMED_FOR, PowerAction};
use crate::domain::radio::{Radio, RadioPort};
use crate::domain::screen::ScreenPort;
use crate::domain::settings::{Settings, SettingsError, SettingsStore};
use crate::domain::sound::{Sound, SoundPort};
use crate::domain::theme::{Appearance, BarStyle, ThemeKind};
use crate::domain::wallpaper;
use crate::domain::workspaces::{Workspaces, WorkspacesPort};

mod calculator;
mod capture;
mod details;
mod groups;
mod hud;
mod notices;
mod previews;
mod spaces;
mod vitals;
mod voice;

/// Los servicios en memoria de un test, a mano para mirar qué les llegó.
struct Rig {
    sound: Arc<MemorySound>,
    wifi: Arc<MemoryRadio>,
    media: Arc<MemoryMedia>,
    scheme: Arc<MemoryColorScheme>,
    screen: Arc<MemoryScreen>,
    recorder: Arc<MemoryRecorder>,
    desktop: Arc<MemoryDesktop>,
    settings: Arc<MemorySettings>,
    power: Arc<MemoryPower>,
    workspaces: Arc<MemoryWorkspaces>,
    previews: Arc<MemoryPreviews>,
    bluetooth: Arc<MemoryRadio>,
    networks: Arc<MemoryNetworks>,
    devices: Arc<MemoryDevices>,
    routes: Arc<MemoryRoutes>,
    notifications: Arc<MemoryNotifications>,
    vitals: Arc<MemoryVitals>,
    voice: Arc<MemoryVoice>,
}

impl Rig {
    fn new() -> Self {
        let wallpaper = Arc::new(wallpaper::generated(64, 36));
        let wifi = Arc::new(MemoryRadio::new(demo::wifi()));
        let bluetooth = Arc::new(MemoryRadio::new(Radio::Unavailable));
        Self {
            sound: Arc::new(MemorySound::new(demo::sound())),
            networks: Arc::new(MemoryNetworks::new(demo::networks(), wifi.clone())),
            devices: Arc::new(MemoryDevices::new(demo::devices(), bluetooth.clone())),
            routes: Arc::new(MemoryRoutes::new(demo::routes())),
            wifi,
            bluetooth,
            media: Arc::new(MemoryMedia::new(Some(demo::now_playing()))),
            scheme: Arc::new(MemoryColorScheme::new(Appearance::Dark)),
            screen: Arc::new(MemoryScreen::new(None)),
            recorder: Arc::new(MemoryRecorder::new(true)),
            desktop: Arc::new(MemoryDesktop::new(
                Some(demo::ACTIVE_WINDOW),
                Some(wallpaper),
            )),
            settings: Arc::new(MemorySettings::new(Settings::default())),
            power: Arc::new(MemoryPower::default()),
            workspaces: Arc::new(MemoryWorkspaces::new(demo::workspaces())),
            previews: Arc::new(MemoryPreviews::default()),
            notifications: Arc::new(MemoryNotifications::default()),
            vitals: Arc::new(MemoryVitals::new(demo::vitals())),
            voice: Arc::new(MemoryVoice::new(demo::voice())),
        }
    }

    fn services(&self) -> Services {
        Services {
            sound: self.sound.clone(),
            wifi: self.wifi.clone(),
            bluetooth: self.bluetooth.clone(),
            networks: self.networks.clone(),
            devices: self.devices.clone(),
            routes: self.routes.clone(),
            media: self.media.clone(),
            color_scheme: self.scheme.clone(),
            screen: self.screen.clone(),
            recorder: self.recorder.clone(),
            desktop: self.desktop.clone(),
            apps: Arc::new(MemoryCatalog(demo::apps())),
            clock: Arc::new(FixedClock(demo::moment())),
            settings: self.settings.clone(),
            power: self.power.clone(),
            workspaces: self.workspaces.clone(),
            previews: self.previews.clone(),
            notifications: self.notifications.clone(),
            vitals: self.vitals.clone(),
            voice: self.voice.clone(),
            system: demo::system(),
        }
    }
}

fn start(cx: &mut TestAppContext, services: Services, mode: Mode) -> Entity<Shell> {
    let (state, problems) = State::read(&services);
    assert_eq!(problems, Vec::<String>::new());
    let shell = cx.new(|cx| Shell::new(services, state, mode, cx));
    cx.run_until_parked();
    shell
}

/// Un Wi-Fi que no se deja cambiar.
struct StuckRadio;

impl RadioPort for StuckRadio {
    fn read(&self) -> Result<Radio, ServiceError> {
        Ok(Radio::On { link: None })
    }

    fn set_enabled(&self, _: bool) -> Result<(), ServiceError> {
        Err(ServiceError::Missing("nmcli".to_string()))
    }

    fn watch(&self, _: Changed) -> Result<Watch, ServiceError> {
        Ok(Watch::idle())
    }
}

/// Unos ajustes que no se dejan guardar.
struct ReadOnlySettings(Mutex<u32>);

impl SettingsStore for ReadOnlySettings {
    fn load(&self) -> Result<Settings, SettingsError> {
        Ok(Settings::default())
    }

    fn save(&self, _: Settings) -> Result<(), SettingsError> {
        *self.0.lock().expect("candado") += 1;
        Err(SettingsError::Write {
            path: "/solo/lectura/settings.toml".into(),
            source: std::io::Error::other("disco lleno"),
        })
    }

    fn persists(&self) -> bool {
        true
    }
}

#[gpui::test]
fn flipping_wifi_switches_the_real_radio(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);

    shell.update(cx, |shell, cx| shell.flip(Control::Wifi, cx));
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.state().wifi.clone()),
        Radio::Off,
        "se ve apagado sin esperar al sistema"
    );
    cx.run_until_parked();
    assert_eq!(rig.wifi.read(), Ok(Radio::Off));

    shell.update(cx, |shell, cx| shell.flip(Control::Wifi, cx));
    cx.run_until_parked();
    assert_eq!(rig.wifi.read(), Ok(demo::wifi()));
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.state().wifi.clone()),
        demo::wifi(),
        "y al acabar se enseña lo que dice el sistema: la red a la que volvió"
    );
}

#[gpui::test]
fn a_radio_the_machine_lacks_cannot_be_flipped(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    shell.update(cx, |shell, cx| shell.flip(Control::Bluetooth, cx));
    cx.run_until_parked();
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.state().bluetooth.clone()),
        Radio::Unavailable
    );
}

#[gpui::test]
fn a_change_that_fails_is_marked_and_the_truth_comes_back(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let mut services = rig.services();
    services.wifi = Arc::new(StuckRadio);
    let shell = start(cx, services, Mode::Desktop);

    shell.update(cx, |shell, cx| shell.flip(Control::Wifi, cx));
    cx.run_until_parked();

    shell.read_with(cx, |shell, _| {
        assert!(shell.is_troubled(Control::Wifi));
        assert!(
            shell.state().wifi.is_on(),
            "sigue encendido, como en el sistema"
        );
    });
}

#[gpui::test]
fn dark_mode_sets_the_system_scheme_and_follows_it(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);

    shell.update(cx, |shell, cx| shell.flip(Control::DarkMode, cx));
    cx.run_until_parked();
    assert_eq!(rig.scheme.read(), Ok(Appearance::Light));

    // Otro programa cambia el modo: el escritorio se entera por el aviso del servicio.
    rig.scheme.set(Appearance::Dark).expect("cambiar");
    cx.executor().advance_clock(SETTLE);
    cx.run_until_parked();
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.state().appearance),
        Appearance::Dark
    );
}

#[gpui::test]
fn dragging_the_volume_writes_the_last_value_and_unmutes(cx: &mut TestAppContext) {
    let rig = Rig::new();
    rig.sound.set_muted(true).expect("silenciar");
    let shell = start(cx, rig.services(), Mode::Desktop);
    assert!(shell.read_with(cx, |shell, _| shell.state().sound.muted));

    shell.update(cx, |shell, cx| {
        for value in [0.50, 0.62, 0.80] {
            shell.set_volume(Level::new(value), cx);
        }
    });
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.state().sound),
        Sound {
            level: Level::new(0.80),
            muted: false
        },
        "se ve al momento"
    );
    cx.run_until_parked();
    assert_eq!(
        rig.sound.read(),
        Ok(Sound {
            level: Level::new(0.80),
            muted: false
        })
    );
}

#[gpui::test]
fn the_mute_and_the_media_buttons_reach_their_services(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);

    shell.update(cx, |shell, cx| {
        shell.toggle_mute(cx);
        shell.transport(Transport::Next, cx);
        shell.transport(Transport::PlayPause, cx);
    });
    cx.run_until_parked();

    assert!(rig.sound.read().expect("leer").muted);
    assert_eq!(rig.media.sent(), [Transport::Next, Transport::PlayPause]);
    let playing = shell.read_with(cx, |shell, _| {
        shell.state().media.as_ref().map(|track| track.playing)
    });
    assert_eq!(playing, Some(false), "estaba sonando y se pausó");
}

#[gpui::test]
fn on_the_desktop_one_panel_is_open_at_a_time(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    let open =
        |cx: &mut TestAppContext| shell.read_with(cx, |shell, _| shell.open_panels().to_vec());
    assert!(open(cx).is_empty(), "al arrancar no hay nada abierto");

    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::ControlCenter, cx));
    assert_eq!(open(cx), [Panel::ControlCenter]);
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Spotlight, cx));
    assert_eq!(open(cx), [Panel::Spotlight], "abrir uno cierra el otro");
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Spotlight, cx));
    assert!(open(cx).is_empty(), "y pulsar otra vez lo cierra");
}

#[gpui::test]
fn the_search_finds_apps_and_launches_the_chosen_one(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);

    shell.update(cx, |shell, cx| {
        shell.toggle_panel(Panel::Spotlight, cx);
        shell.type_text("pa", cx);
        shell.type_text("nx", cx);
        shell.erase(cx);
    });
    let names = shell.read_with(cx, |shell, _| {
        assert_eq!(shell.query(), "pan");
        shell
            .hits()
            .iter()
            .map(|hit| match hit {
                Hit::Answer { result } => format!("={result}"),
                Hit::App(app) => app.name.clone(),
                Hit::Web { query } => format!("web:{query}"),
            })
            .collect::<Vec<_>>()
    });
    assert_eq!(names, ["Pantalla", "Panel de control", "web:pan"]);

    shell.update(cx, |shell, cx| {
        shell.select(-1, cx);
        assert_eq!(shell.selected(), 0, "no se sale por arriba");
        shell.select(1, cx);
        shell.open_selected(cx);
    });
    cx.run_until_parked();

    assert_eq!(
        rig.desktop.launched(),
        [Launch {
            command: vec!["panel".to_string()],
            in_terminal: false
        }]
    );
    assert!(shell.read_with(cx, |shell, _| shell.open_panels().is_empty()));

    // Al volver a abrirlo empieza vacío.
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Spotlight, cx));
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.query(), "");
        assert!(shell.hits().is_empty());
    });
}

/// Una pantalla que se deja ver pero no capturar: falta el programa con el que se elige la zona.
struct NoCapture(Arc<MemoryScreen>);

impl ScreenPort for NoCapture {
    fn snapshot(&self) -> Result<image::RgbImage, ServiceError> {
        self.0.snapshot()
    }

    fn capture(
        &self,
        _area: crate::domain::screen::Area,
        _windows: &[crate::domain::layout::Rect],
    ) -> Result<Option<std::path::PathBuf>, ServiceError> {
        Err(ServiceError::Missing("slurp".to_string()))
    }
}

/// La captura cierra el panel antes de hacerse: si falla, su pieza lo dice cuando el panel
/// vuelve a estar a la vista.
#[gpui::test]
fn a_capture_that_fails_is_told_on_its_control(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let services = Services {
        screen: Arc::new(NoCapture(rig.screen.clone())),
        ..rig.services()
    };
    let shell = start(cx, services, Mode::Desktop);
    shell.update(cx, |shell, cx| {
        shell.toggle_panel(Panel::ControlCenter, cx);
        // Portado a la API de hoy: la captura de una zona se pide con shoot(Area::Region).
        shell.shoot(crate::domain::screen::Area::Region, cx);
    });
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| {
        assert!(shell.open_panels().is_empty(), "se quitó de en medio");
        assert!(shell.is_troubled(Control::Capture), "el fallo llegó");
    });

    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::ControlCenter, cx));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| {
        assert!(shell.is_open(Panel::ControlCenter));
        assert!(
            shell.is_troubled(Control::Capture),
            "con el panel a la vista, la pieza de la captura dice que no se pudo"
        );
    });
}

#[gpui::test]
fn the_theme_and_the_bar_are_saved_when_chosen(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    shell.update(cx, |shell, cx| {
        shell.set_theme(ThemeKind::Vibrancy, cx);
        shell.set_menu_bar(BarStyle::WithBackground, cx);
    });
    let expected = Settings {
        theme: ThemeKind::Vibrancy,
        menu_bar: BarStyle::WithBackground,
        ..Settings::default()
    };
    assert_eq!(rig.settings.load().expect("cargar"), expected);
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.state().settings, expected);
        assert_eq!(shell.notice(), None);
        assert!(!shell.keeps_settings(), "en memoria no duran");
    });
}

#[gpui::test]
fn a_failed_save_is_shown_and_keeps_the_choice_on_screen(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let mut services = rig.services();
    services.settings = Arc::new(ReadOnlySettings(Mutex::new(0)));
    let shell = start(cx, services, Mode::Desktop);

    shell.update(cx, |shell, cx| shell.set_theme(ThemeKind::Vibrancy, cx));

    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.state().settings.theme, ThemeKind::Vibrancy);
        let notice = shell.notice().expect("hay aviso");
        assert!(notice.contains("no se pudo guardar"), "{notice}");
    });
}

#[gpui::test]
fn the_demo_shows_every_panel_with_a_search_already_typed(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Demo);
    shell.update(cx, |shell, cx| {
        assert_eq!(shell.open_panels().len(), 4);
        assert_eq!(shell.query(), demo::QUERY);
        assert_eq!(shell.hits().len(), 3);
        assert_eq!(shell.clock().as_ref(), "Sat 26 Dec  8:31 PM");
        // En la demostración cada pieza se abre y se cierra por separado, y nada la cierra sola.
        shell.toggle_panel(Panel::Spotlight, cx);
        assert_eq!(
            shell.open_panels(),
            [Panel::ControlCenter, Panel::SystemMenu, Panel::Workspaces]
        );
        shell.shoot(crate::domain::screen::Area::Region, cx);
        assert_eq!(shell.open_panels().len(), 3);
    });
}

/// Con solo dejar el puntero en un elemento de la barra se abre su panel; al irse, se cierra.
#[gpui::test]
fn resting_the_pointer_on_the_bar_opens_a_panel_and_leaving_closes_it(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    let open =
        |cx: &mut TestAppContext| shell.read_with(cx, |shell, _| shell.open_panels().to_vec());
    let wait = |cx: &mut TestAppContext, time| {
        cx.executor().advance_clock(time);
        cx.run_until_parked();
    };

    shell.update(cx, |shell, cx| {
        shell.aim("logo", Panel::SystemMenu, true, cx)
    });
    wait(cx, DWELL / 2);
    assert!(
        open(cx).is_empty(),
        "todavía no: hay que quedarse un momento"
    );
    wait(cx, DWELL);
    assert_eq!(open(cx), [Panel::SystemMenu]);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.hold()),
        Some(Hold::Hover)
    );

    // Cruza de la barra al panel: sale de una y tarda un poco en llegar al otro.
    shell.update(cx, |shell, cx| {
        shell.aim("logo", Panel::SystemMenu, false, cx)
    });
    wait(cx, GRACE / 2);
    shell.update(cx, |shell, cx| shell.linger(true, cx));
    wait(cx, GRACE * 2);
    assert_eq!(open(cx), [Panel::SystemMenu], "llegó a tiempo");

    shell.update(cx, |shell, cx| shell.linger(false, cx));
    wait(cx, GRACE / 2);
    assert_eq!(open(cx), [Panel::SystemMenu], "aguanta un momento");
    wait(cx, GRACE);
    assert!(open(cx).is_empty());
}

#[gpui::test]
fn passing_over_the_bar_opens_nothing_and_a_click_pins_the_panel(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    let open =
        |cx: &mut TestAppContext| shell.read_with(cx, |shell, _| shell.open_panels().to_vec());
    let wait = |cx: &mut TestAppContext, time| {
        cx.executor().advance_clock(time);
        cx.run_until_parked();
    };

    shell.update(cx, |shell, cx| {
        shell.aim("switches", Panel::ControlCenter, true, cx);
        shell.aim("switches", Panel::ControlCenter, false, cx);
    });
    wait(cx, DWELL * 3);
    assert!(open(cx).is_empty(), "solo pasaba por ahí");

    shell.update(cx, |shell, cx| {
        shell.aim("switches", Panel::ControlCenter, true, cx);
        shell.press(Panel::ControlCenter, cx);
    });
    assert_eq!(open(cx), [Panel::ControlCenter]);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.hold()),
        Some(Hold::Pinned)
    );
    shell.update(cx, |shell, cx| {
        shell.aim("switches", Panel::ControlCenter, false, cx)
    });
    wait(cx, GRACE * 3);
    assert_eq!(
        open(cx),
        [Panel::ControlCenter],
        "fijo: no se cierra al irse"
    );
    shell.update(cx, |shell, cx| shell.press(Panel::ControlCenter, cx));
    assert!(open(cx).is_empty());
}

/// Una orden de apagar a medias se olvida sola, y también al cerrarse el menú.
#[gpui::test]
fn an_armed_power_order_expires_and_does_not_outlive_its_menu(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    let armed = |cx: &mut TestAppContext| shell.read_with(cx, |shell, _| shell.armed());

    shell.update(cx, |shell, cx| {
        shell.toggle_panel(Panel::SystemMenu, cx);
        shell.power(PowerAction::Restart, cx);
    });
    assert_eq!(armed(cx), Some(PowerAction::Restart));
    cx.executor().advance_clock(ARMED_FOR);
    cx.run_until_parked();
    assert_eq!(armed(cx), None, "pasó su tiempo");

    shell.update(cx, |shell, cx| {
        shell.power(PowerAction::ShutDown, cx);
        shell.close_panels(cx);
    });
    assert_eq!(armed(cx), None, "se cerró el menú");
    shell.update(cx, |shell, cx| {
        shell.toggle_panel(Panel::SystemMenu, cx);
        shell.power(PowerAction::ShutDown, cx);
    });
    cx.run_until_parked();
    assert!(
        rig.power.done().is_empty(),
        "vuelve a ser la primera pulsación"
    );
    shell.update(cx, |shell, cx| shell.power(PowerAction::ShutDown, cx));
    cx.run_until_parked();
    assert_eq!(rig.power.done(), [PowerAction::ShutDown]);
}

/// El espacio de trabajo que el escritorio tiene por el de la pantalla.
fn space(shell: &Entity<Shell>, cx: &mut TestAppContext) -> Option<u32> {
    shell.read_with(cx, |shell, _| shell.state().workspaces.active())
}
