use std::sync::Arc;
use std::{fs, io};

use gpui::{
    AppContext as _, Bounds, Entity, Modifiers, MouseButton, Pixels, TestAppContext,
    VisualTestContext, point, px,
};

use crate::domain::layout::{self, BAR_HEIGHT, Control, MENU_PAD, SLOTS};
use crate::domain::memory::{
    Launch, MemoryDesktop, MemoryPower, MemoryRadio, MemoryVitals, demo as data,
};
use crate::domain::power::PowerAction;
use crate::domain::radio::Radio;
use crate::domain::settings::{Settings, SettingsError, SettingsStore};
use crate::domain::theme::{Appearance, BarStyle, ThemeKind};
use crate::domain::vitals::Vitals;
use crate::domain::wallpaper;
use crate::ui::demo::{self, DemoView};
use crate::ui::desktop::{HangingView, Pace, SearchView};
use crate::ui::shell::{Mode, Panel, Services, Shell, State};

mod calculator;
mod capture;
mod details;
mod hud;
mod monitor;
mod notices;
mod search;
mod spaces;
mod voice;

/// Unos ajustes que no se dejan guardar.
struct ReadOnlySettings;

impl SettingsStore for ReadOnlySettings {
    fn load(&self) -> Result<Settings, SettingsError> {
        Ok(Settings::default())
    }

    fn save(&self, _: Settings) -> Result<(), SettingsError> {
        Err(SettingsError::Write {
            path: "settings.toml".into(),
            source: io::Error::other("solo lectura"),
        })
    }

    fn persists(&self) -> bool {
        true
    }
}

fn services() -> Services {
    let wallpaper = Arc::new(wallpaper::generated(96, 54));
    Services::demo(wallpaper, Settings::default(), Appearance::Dark)
}

fn shell(cx: &mut TestAppContext, services: Services, mode: Mode) -> Entity<Shell> {
    let (state, problems) = State::read(&services);
    assert_eq!(problems, Vec::<String>::new());
    cx.new(|cx| Shell::new(services, state, mode, cx))
}

fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// La ventana de demostración, con todo a la vista.
fn open_demo(
    cx: &mut TestAppContext,
    services: Services,
) -> (Entity<Shell>, &mut VisualTestContext) {
    cx.update(demo::bind_keys);
    let shell = shell(cx, services, Mode::Demo);
    let view_shell = shell.clone();
    let (_, cx) = cx.add_window_view(|window, cx| DemoView::new(view_shell, window, cx));
    redraw(cx);
    (shell, cx)
}

/// La superficie de los paneles del escritorio de verdad, con `panel` abierto. Como en pantalla,
/// empieza bajo la barra.
fn open_panels(
    cx: &mut TestAppContext,
    services: Services,
    panel: Panel,
) -> (Entity<Shell>, &mut VisualTestContext) {
    let shell = shell(cx, services, Mode::Desktop);
    shell.update(cx, |shell, cx| shell.toggle_panel(panel, cx));
    let view_shell = shell.clone();
    let behind = Arc::new(wallpaper::generated(96, 54));
    let origin = (0.0, BAR_HEIGHT);
    let stage_of = |window: &gpui::Window| {
        let size = window.viewport_size();
        (f32::from(size.width), f32::from(size.height) + BAR_HEIGHT)
    };
    // El buscador va en su superficie, con el teclado; lo demás, en la que cuelga de la barra.
    let cx = if panel == Panel::Spotlight {
        let (_, cx) = cx.add_window_view(|window, cx| {
            SearchView::new(
                view_shell,
                Some(behind),
                stage_of(window),
                origin,
                window,
                cx,
            )
        });
        cx
    } else {
        let (view, cx) = cx.add_window_view(|window, cx| {
            HangingView::new(
                view_shell,
                stage_of(window),
                origin,
                Pace::Still,
                window,
                cx,
            )
        });
        view.update(cx, |view, cx| view.show(behind, cx));
        cx
    };
    redraw(cx);
    (shell, cx)
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} no está pintado"))
}

/// Pulsa en el centro de lo que lleva `selector` y vuelve a pintar.
fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let center = bounds(cx, selector).center();
    cx.simulate_click(center, Modifiers::none());
    redraw(cx);
}

fn painted(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

/// El tema solo cambia el estilo: los mismos controles están y responden en los dos.
#[gpui::test]
fn the_same_controls_work_in_both_themes(cx: &mut TestAppContext) {
    let (shell, cx) = open_demo(cx, services());
    for theme in ThemeKind::ALL {
        shell.update(cx, |shell, cx| shell.set_theme(theme, cx));
        redraw(cx);
        for slot in SLOTS {
            let selector: &'static str = format!("control-{:?}", slot.control).leak();
            assert!(painted(cx, selector), "{theme:?}: falta {selector}");
        }
        let before = shell.read_with(cx, |shell, _| shell.state().wifi.is_on());
        click(cx, "toggle-Wifi");
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.state().wifi.is_on()),
            !before,
            "{theme:?}"
        );
    }
}

#[gpui::test]
fn every_control_of_the_panel_does_its_job(cx: &mut TestAppContext) {
    let (shell, cx) = open_demo(cx, services());
    let state = |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.state().clone());

    click(cx, "toggle-Bluetooth");
    assert_eq!(state(cx).bluetooth, Radio::Off);
    click(cx, "control-DarkMode");
    assert_eq!(state(cx).appearance, Appearance::Light);
    click(cx, "media-toggle");
    assert_eq!(state(cx).media.map(|track| track.playing), Some(false));
    click(cx, "sound-mute");
    assert!(state(cx).sound.muted);
    click(cx, "sound-mute");
    assert!(!state(cx).sound.muted);
}

#[gpui::test]
fn pressing_and_dragging_the_track_sets_the_volume(cx: &mut TestAppContext) {
    let (shell, cx) = open_demo(cx, services());
    let level = |cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, _| shell.state().sound.level.get())
    };
    let track = bounds(cx, "sound-track");
    let size = cx.update(|window, _| window.viewport_size());
    let wanted = layout::layout(f32::from(size.width), f32::from(size.height)).sound_track();
    assert_eq!(
        f32::from(track.left()),
        wanted.x,
        "la pista está donde dice la geometría"
    );
    assert_eq!(f32::from(track.size.width), wanted.width);
    let at = |fraction: f32| point(track.left() + track.size.width * fraction, track.center().y);

    cx.simulate_mouse_down(at(0.75), MouseButton::Left, Modifiers::none());
    redraw(cx);
    let pressed = level(cx);
    assert!((pressed - wanted.value_at(f32::from(at(0.75).x))).abs() < 1e-4);
    assert!(pressed > 0.7 && pressed < 0.8, "{pressed}");

    // El primer movimiento empieza el arrastre; los siguientes mueven el tirador.
    for fraction in [0.70, 0.40, 0.25] {
        cx.simulate_mouse_move(at(fraction), MouseButton::Left, Modifiers::none());
        redraw(cx);
    }
    let dragged = level(cx);
    assert!((dragged - wanted.value_at(f32::from(at(0.25).x))).abs() < 1e-4);

    // Fuera de la pista se queda en el tope.
    cx.simulate_mouse_move(
        point(px(0.0), px(0.0)),
        MouseButton::Left,
        Modifiers::none(),
    );
    redraw(cx);
    assert_eq!(level(cx), 0.0);
    cx.simulate_mouse_up(
        point(px(0.0), px(0.0)),
        MouseButton::Left,
        Modifiers::none(),
    );
    redraw(cx);
    assert_eq!(level(cx), 0.0, "al soltar se queda donde estaba");
}

#[gpui::test]
fn the_menu_bar_opens_and_closes_each_panel(cx: &mut TestAppContext) {
    let (_shell, cx) = open_demo(cx, services());
    let pairs = [
        ("bar-control-center", "control-Wifi"),
        ("bar-search", "spotlight"),
        ("bar-system", "system-menu"),
    ];
    for (item, piece) in pairs {
        assert!(painted(cx, piece), "{piece} empieza abierto");
        click(cx, item);
        assert!(!painted(cx, piece), "{item} cierra {piece}");
        for (_, other) in pairs.iter().filter(|(_, other)| *other != piece) {
            assert!(painted(cx, other), "{item} no toca {other}");
        }
        click(cx, item);
        assert!(painted(cx, piece), "{item} vuelve a abrir {piece}");
    }
}

/// Con fondo o sin él, la barra lleva lo mismo y responde igual.
#[gpui::test]
fn the_menu_bar_shows_the_system_state_with_and_without_background(cx: &mut TestAppContext) {
    let (shell, cx) = open_demo(cx, services());
    for theme in ThemeKind::ALL {
        for style in BarStyle::ALL {
            shell.update(cx, |shell, cx| {
                shell.set_theme(theme, cx);
                shell.set_menu_bar(style, cx);
            });
            redraw(cx);
            let items = [
                "bar-system",
                "bar-sound",
                "bar-bluetooth",
                "bar-wifi",
                "bar-search",
                "bar-control-center",
                "bar-clock",
            ];
            for item in items {
                assert!(painted(cx, item), "{theme:?} {style:?}: falta {item}");
            }
        }
    }
    let width = cx.update(|window, _| window.viewport_size().width);
    let item = bounds(cx, "bar-control-center");
    let wifi = bounds(cx, "control-Wifi");
    assert!(
        item.bottom() <= wifi.top(),
        "la barra queda encima del panel"
    );
    assert!(
        item.right() < width && item.left() > width / 2.0,
        "los iconos de estado van a la derecha"
    );
    assert!(bounds(cx, "bar-system").left() < width / 4.0);
}

#[gpui::test]
fn a_radio_the_machine_lacks_has_no_icon_in_the_bar(cx: &mut TestAppContext) {
    let mut services = services();
    services.bluetooth = Arc::new(MemoryRadio::new(Radio::Unavailable));
    let (_shell, cx) = open_demo(cx, services);
    assert!(painted(cx, "bar-wifi"));
    assert!(!painted(cx, "bar-bluetooth"));
    assert!(
        painted(cx, "control-Bluetooth"),
        "en el panel sigue, apagado"
    );
}

#[gpui::test]
fn the_system_menu_and_the_keyboard_change_theme_and_bar(cx: &mut TestAppContext) {
    let (shell, cx) = open_demo(cx, services());
    let chosen = |cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, _| {
            let state = shell.state();
            (
                state.settings.theme,
                state.appearance,
                state.settings.menu_bar,
            )
        })
    };
    assert_eq!(
        chosen(cx),
        (
            ThemeKind::LiquidGlass,
            Appearance::Dark,
            BarStyle::Transparent
        )
    );

    click(cx, "menu-vibrancy");
    click(cx, "menu-with-background");
    assert_eq!(
        chosen(cx),
        (
            ThemeKind::Vibrancy,
            Appearance::Dark,
            BarStyle::WithBackground
        ),
        "el menú elige tema y barra; el modo va en el panel de control"
    );

    cx.simulate_keystrokes("1 c t");
    redraw(cx);
    assert_eq!(
        chosen(cx),
        (
            ThemeKind::LiquidGlass,
            Appearance::Light,
            BarStyle::Transparent
        )
    );
    assert!(
        !painted(cx, "menu-quit"),
        "en la demostración no hay barra que cerrar"
    );
}

/// El cristal del menú mide lo que sus renglones: ni sobra ni se sale ninguno.
#[gpui::test]
fn the_system_menu_hangs_under_the_bar_and_its_rows_fill_the_glass(cx: &mut TestAppContext) {
    let (_shell, cx) = open_panels(cx, services(), Panel::SystemMenu);
    let menu = bounds(cx, "system-menu");
    let pad = px(MENU_PAD);
    assert_eq!(
        (menu.left(), menu.top()),
        (px(8.0), px(6.0)),
        "a ras del principio de la barra, con un hueco debajo de ella"
    );
    assert_eq!(bounds(cx, "menu-header").top(), menu.top() + pad);
    assert_eq!(
        bounds(cx, "menu-quit").bottom(),
        menu.bottom() - pad,
        "el último renglón acaba donde el aire del menú"
    );
    assert!(
        painted(cx, "logo-neutral"),
        "un sistema sin logotipo propio"
    );
    assert!(!painted(cx, "menu-notice"), "sin nada que avisar");
}

#[gpui::test]
fn a_choice_that_cannot_be_saved_is_told_in_the_menu_which_grows_to_fit_it(
    cx: &mut TestAppContext,
) {
    let mut services = services();
    services.settings = Arc::new(ReadOnlySettings);
    let (_shell, cx) = open_panels(cx, services, Panel::SystemMenu);
    let short = bounds(cx, "system-menu").size.height;

    click(cx, "menu-vibrancy");

    assert!(painted(cx, "menu-notice"));
    let menu = bounds(cx, "system-menu");
    assert!(menu.size.height > short);
    assert_eq!(
        bounds(cx, "menu-quit").bottom(),
        menu.bottom() - px(MENU_PAD),
        "y salir sigue siendo el último renglón"
    );
}

#[gpui::test]
fn the_logo_of_the_system_goes_in_the_bar_and_in_its_menu(cx: &mut TestAppContext) {
    let folder = std::env::temp_dir().join(format!("lcp-logo-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("carpeta");
    let drawing = folder.join("logo.svg");
    fs::write(
        &drawing,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path d="M0 8L4 0l4 8z"/></svg>"#,
    )
    .expect("logotipo");
    let mut services = services();
    services.system.logo = Some(drawing);
    let (_shell, cx) = open_demo(cx, services);
    assert!(
        painted(cx, "logo-drawing") && !painted(cx, "logo-neutral"),
        "un dibujo se pinta con la tinta de la barra"
    );
    let item = bounds(cx, "bar-system");
    assert!(item.top() >= px(6.0) && item.bottom() <= px(BAR_HEIGHT));
    fs::remove_dir_all(folder).expect("limpiar");
}

#[gpui::test]
fn typing_in_the_search_finds_apps_and_enter_launches_one(cx: &mut TestAppContext) {
    let desktop = Arc::new(MemoryDesktop::new(None, None));
    let mut services = services();
    services.desktop = desktop.clone();
    let (shell, cx) = open_panels(cx, services, Panel::Spotlight);
    assert!(painted(cx, "spotlight"));
    assert!(!painted(cx, "hit-0"), "vacío no enseña resultados");
    let field_only = bounds(cx, "spotlight").size.height;

    cx.simulate_keystrokes("p a n x backspace");
    redraw(cx);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.query().to_string()),
        "pan"
    );
    assert!(painted(cx, "hit-0") && painted(cx, "hit-2") && !painted(cx, "hit-3"));
    assert!(
        bounds(cx, "spotlight").size.height > field_only,
        "el buscador crece con sus resultados"
    );

    cx.simulate_keystrokes("down up down enter");
    redraw(cx);
    assert_eq!(
        desktop.launched(),
        [Launch {
            command: vec!["panel".to_string()],
            in_terminal: false
        }]
    );
    assert!(shell.read_with(cx, |shell, _| shell.open_panels().is_empty()));
    assert!(!painted(cx, "spotlight"));
}

#[gpui::test]
fn a_result_can_also_be_opened_with_a_click(cx: &mut TestAppContext) {
    let desktop = Arc::new(MemoryDesktop::new(None, None));
    let mut services = services();
    services.desktop = desktop.clone();
    let (shell, cx) = open_panels(cx, services, Panel::Spotlight);
    shell.update(cx, |shell, cx| shell.type_text("archivos", cx));
    redraw(cx);

    click(cx, "hit-0");

    assert_eq!(
        desktop.launched()[0].command,
        ["nautilus", "--new-window"],
        "lo que dice su entrada"
    );
}

#[gpui::test]
fn a_click_outside_closes_the_panel_and_a_click_on_it_does_not(cx: &mut TestAppContext) {
    let (shell, cx) = open_panels(cx, services(), Panel::ControlCenter);
    let open =
        |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.open_panels().to_vec());

    // El hueco de «lo que suena» no hace nada, pero es parte del panel.
    let tile = bounds(cx, "control-NowPlaying");
    cx.simulate_click(
        point(tile.right() - px(6.0), tile.top() + px(6.0)),
        Modifiers::none(),
    );
    redraw(cx);
    assert_eq!(open(cx), [Panel::ControlCenter]);

    cx.simulate_click(point(px(40.0), px(300.0)), Modifiers::none());
    redraw(cx);
    assert!(open(cx).is_empty(), "pulsar fuera lo cierra");
    assert!(!painted(cx, "control-Wifi"), "y ya no se pinta");
}

#[gpui::test]
fn the_system_menu_of_the_desktop_can_quit_and_closes_with_a_click_outside(
    cx: &mut TestAppContext,
) {
    let (shell, cx) = open_panels(cx, services(), Panel::SystemMenu);
    assert!(painted(cx, "menu-quit"), "en el escritorio se puede salir");
    click(cx, "menu-header");
    assert!(shell.read_with(cx, |shell, _| shell.is_open(Panel::SystemMenu)));
    cx.simulate_click(point(px(700.0), px(300.0)), Modifiers::none());
    redraw(cx);
    assert!(shell.read_with(cx, |shell, _| shell.open_panels().is_empty()));
    assert!(!painted(cx, "system-menu"));
}

/// El buscador es el único panel con teclado: lo que cuelga de la barra no lo coge nunca.
#[gpui::test]
fn escape_closes_the_search(cx: &mut TestAppContext) {
    let (shell, cx) = open_panels(cx, services(), Panel::Spotlight);
    assert!(painted(cx, "spotlight"));
    cx.simulate_keystrokes("escape");
    redraw(cx);
    assert!(shell.read_with(cx, |shell, _| shell.open_panels().is_empty()));
    assert!(!painted(cx, "spotlight"));
}

/// Apagar y reiniciar piden dos pulsaciones en su renglón: una suelta no apaga nada.
#[gpui::test]
fn restart_and_shut_down_take_two_clicks_on_their_row(cx: &mut TestAppContext) {
    let power = Arc::new(MemoryPower::default());
    let mut services = services();
    services.power = power.clone();
    let (shell, cx) = open_panels(cx, services, Panel::SystemMenu);
    let armed = |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.armed());

    click(cx, "menu-restart");
    assert_eq!(armed(cx), Some(PowerAction::Restart));
    assert!(power.done().is_empty(), "una pulsación solo lo arma");
    click(cx, "menu-shut-down");
    assert_eq!(armed(cx), Some(PowerAction::ShutDown), "cambiar de idea");
    assert!(power.done().is_empty());
    click(cx, "menu-shut-down");
    assert_eq!(power.done(), [PowerAction::ShutDown]);
    assert_eq!(armed(cx), None);
}

/// La superficie empieza bajo la barra: las piezas se pintan desplazadas esa altura.
#[gpui::test]
fn the_pieces_keep_their_place_on_screen_inside_the_surface(cx: &mut TestAppContext) {
    let (_shell, cx) = open_panels(cx, services(), Panel::ControlCenter);
    let size = cx.update(|window, _| window.viewport_size());
    let stage = (f32::from(size.width), f32::from(size.height) + BAR_HEIGHT);
    let layout = layout::layout(stage.0, stage.1);
    let wifi = layout.rect_of(Control::Wifi);
    let painted = bounds(cx, "control-Wifi");
    assert_eq!(f32::from(painted.left()), wifi.x);
    assert_eq!(f32::from(painted.top()), wifi.y - BAR_HEIGHT);
    assert_eq!(
        (
            f32::from(painted.size.width),
            f32::from(painted.size.height)
        ),
        (wifi.width, wifi.height)
    );
}

#[gpui::test]
fn the_panels_show_what_the_demo_data_says(cx: &mut TestAppContext) {
    let (shell, cx) = open_demo(cx, services());
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.query(), data::QUERY);
        assert_eq!(shell.state().active_app().as_deref(), Some("Archivos"));
    });
    for selector in ["hit-0", "hit-1", "hit-2", "media-previous", "media-next"] {
        assert!(painted(cx, selector), "falta {selector}");
    }
}

/// La vista de los espacios enseña una miniatura por espacio; pulsar una lleva a él y la cierra.
#[gpui::test]
fn the_spaces_view_shows_each_space_and_a_click_goes_there(cx: &mut TestAppContext) {
    let (shell, cx) = open_panels(cx, services(), Panel::Workspaces);
    for selector in ["spaces", "space-1", "space-2", "space-3"] {
        assert!(painted(cx, selector), "falta {selector}");
    }
    click(cx, "space-3");
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.state().workspaces.active(), Some(3));
        assert!(shell.open_panels().is_empty());
    });
    assert!(!painted(cx, "spaces"));
}

#[gpui::test]
fn the_demo_shows_the_spaces_and_marks_the_one_picked(cx: &mut TestAppContext) {
    let (shell, cx) = open_demo(cx, services());
    assert!(painted(cx, "spaces") && painted(cx, "bar-space-2"));
    click(cx, "space-2");
    let active = shell.read_with(cx, |shell, _| shell.state().workspaces.active());
    assert_eq!(active, Some(2));
    assert!(
        painted(cx, "spaces"),
        "en la demostración todo sigue a la vista"
    );
}
