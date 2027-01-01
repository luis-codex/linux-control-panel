use super::*;
use crate::domain::memory::demo;
use crate::domain::radio::Radio;
use crate::domain::shared::service::{Changed, Watch};
use crate::domain::sound::Level;
use crate::domain::theme::{BarStyle, ThemeKind};

fn services() -> Services {
    let wallpaper = Arc::new(wallpaper::generated(64, 36));
    Services::demo(wallpaper, Settings::default(), Appearance::Light)
}

#[test]
fn everything_is_read_from_the_services() {
    let services = services();
    let (state, problems) = State::read(&services);
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(state.sound, demo::sound());
    assert_eq!(state.wifi, demo::wifi());
    assert_eq!(state.bluetooth, demo::bluetooth());
    assert_eq!(state.media, Some(demo::now_playing()));
    assert_eq!(state.appearance, Appearance::Light);
    assert_eq!(state.active_app().as_deref(), Some("Archivos"));
    assert_eq!(state.apps, demo::apps());
    assert_eq!(state.wallpaper.dimensions(), (64, 36));
    assert_eq!(state.moment.label(), "Sat 26 Dec  8:31 PM");
}

#[test]
fn what_was_chosen_before_is_loaded() {
    let chosen = Settings {
        theme: ThemeKind::Vibrancy,
        menu_bar: BarStyle::WithBackground,
        ..Settings::default()
    };
    let wallpaper = Arc::new(wallpaper::generated(64, 36));
    let services = Services::demo(wallpaper, chosen, Appearance::Dark);
    assert_eq!(State::read(&services).0.settings, chosen);
}

#[test]
fn applying_news_says_whether_anything_changed() {
    let (mut state, _) = State::read(&services());
    assert!(!state.apply(News::Wifi(demo::wifi())), "lo mismo que había");
    assert!(state.apply(News::Wifi(Radio::Off)));
    assert_eq!(state.wifi, Radio::Off);
    let quieter = Sound {
        level: Level::new(0.1),
        muted: false,
    };
    assert!(state.apply(News::Sound(quieter)));
    assert!(state.apply(News::ActiveWindow(None)));
    assert_eq!(state.active_app(), None);
}

#[test]
fn the_wallpaper_only_changes_when_the_desktop_gives_another_image() {
    let (mut state, _) = State::read(&services());
    let same = state.wallpaper.clone();
    assert!(!state.apply(News::Wallpaper(Some(same))));
    assert!(
        !state.apply(News::Wallpaper(None)),
        "sin dato se queda el que había"
    );
    let other = Arc::new(wallpaper::generated(32, 18));
    assert!(state.apply(News::Wallpaper(Some(other))));
    assert_eq!(state.wallpaper.dimensions(), (32, 18));
    assert_eq!(state.wallpaper_small.dimensions(), (32, 18));

    // Con cada fondo va su copia pequeña, de la que salen las miniaturas de los espacios.
    let large = Arc::new(wallpaper::generated(1920, 1080));
    assert!(state.apply(News::Wallpaper(Some(large))));
    assert_eq!(state.wallpaper.dimensions(), (1920, 1080));
    assert_eq!(state.wallpaper_small.dimensions(), (768, 432));
}

#[test]
fn a_silent_service_shows_as_unavailable_or_keeps_what_was_known() {
    assert!(matches!(
        silence(Signal::Wifi),
        Some(News::Wifi(Radio::Unavailable))
    ));
    assert!(matches!(silence(Signal::Media), Some(News::Media(None))));
    assert!(silence(Signal::Sound).is_none());
    assert!(silence(Signal::Apps).is_none());
}

/// Sin fondo conocido se usa uno generado, y lo que falla se cuenta sin detener el arranque.
#[test]
fn a_desktop_without_wallpaper_gets_a_spare_one() {
    let mut services = services();
    services.desktop = Arc::new(MemoryDesktop::new(None, None));
    services.screen = Arc::new(MemoryScreen::new(None));
    let (state, problems) = State::read(&services);
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(state.wallpaper.dimensions(), SPARE_WALLPAPER);
    assert_eq!(state.active_app(), None);
}

/// Un sonido que no contesta, como antes de que arranque el servidor de audio.
struct NoSound;

impl SoundPort for NoSound {
    fn read(&self) -> Result<Sound, ServiceError> {
        Err(ServiceError::Missing("wpctl".to_string()))
    }

    fn set_level(&self, _: Level) -> Result<(), ServiceError> {
        Ok(())
    }

    fn set_muted(&self, _: bool) -> Result<(), ServiceError> {
        Ok(())
    }

    fn watch(&self, _: Changed) -> Result<Watch, ServiceError> {
        Ok(Watch::idle())
    }
}

#[test]
fn what_could_not_be_read_is_known_to_be_missing_until_it_answers() {
    let mut services = services();
    services.sound = Arc::new(NoSound);
    let (mut state, problems) = State::read(&services);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(state.sound, Sound::default(), "se enseña lo de fábrica");
    assert!(
        state.heard(Signal::Sound, true),
        "lo primero que se lea no es un cambio"
    );
    assert!(!state.heard(Signal::Sound, true), "lo siguiente, sí");
    assert!(!state.heard(Signal::Wifi, true), "lo demás se leyó bien");
    // Si vuelve a callar, lo que diga al volver tampoco es un cambio.
    assert!(!state.heard(Signal::Sound, false));
    assert!(state.heard(Signal::Sound, true));
}
