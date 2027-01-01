use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AppContext as _, Bounds, Entity, Modifiers, MouseExitEvent, Pixels, TestAppContext,
    VisualTestContext, point, px,
};

use super::{Desktop, HangingView, Pace};
use crate::domain::layout::{self, BAR_HEIGHT};
use crate::domain::memory::MemoryScreen;
use crate::domain::panels::{DWELL, GRACE};
use crate::domain::settings::Settings;
use crate::domain::sound::Nudge;
use crate::domain::theme::Appearance;
use crate::domain::wallpaper;
use crate::ui::menu_bar::BarView;
use crate::ui::shell::{Hold, Mode, Panel, Services, Shell, State};

mod moving;

fn shell(cx: &mut TestAppContext) -> Entity<Shell> {
    let wallpaper = Arc::new(wallpaper::generated(96, 54));
    let services = Services::demo(wallpaper, Settings::default(), Appearance::Dark);
    let (state, _) = State::read(&services);
    cx.new(|cx| Shell::new(services, state, Mode::Desktop, cx))
}

fn open(
    cx: &mut TestAppContext,
    pace: Pace,
) -> (Entity<Shell>, Entity<HangingView>, &mut VisualTestContext) {
    let shell = shell(cx);
    let view_shell = shell.clone();
    let (view, cx) = cx.add_window_view(|window, cx| {
        let size = window.viewport_size();
        let stage = (f32::from(size.width), f32::from(size.height) + BAR_HEIGHT);
        HangingView::new(view_shell, stage, (0.0, BAR_HEIGHT), pace, window, cx)
    });
    (shell, view, cx)
}

/// La barra del escritorio en su superficie.
fn open_bar(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    let shell = shell(cx);
    let view_shell = shell.clone();
    let (_, cx) = cx.add_window_view(|window, cx| {
        let size = window.viewport_size();
        let stage = (f32::from(size.width), f32::from(size.height));
        BarView::new(view_shell, stage, cx)
    });
    redraw(cx);
    (shell, cx)
}

fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn painted(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} no está pintado"))
}

fn wait(cx: &mut VisualTestContext, time: std::time::Duration) {
    cx.executor().advance_clock(time);
    redraw(cx);
}

/// El cristal se fabrica con lo que hay en pantalla: sin eso todavía no hay panel que enseñar.
#[gpui::test]
fn a_panel_shows_once_the_screen_behind_is_known_and_leaves_nothing_when_closed(
    cx: &mut TestAppContext,
) {
    let (shell, view, cx) = open(cx, Pace::Still);
    redraw(cx);
    assert!(!painted(cx, "control-Wifi"), "cerrada no pinta nada");

    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::ControlCenter, cx));
    redraw(cx);
    assert!(!painted(cx, "control-Wifi"), "aún no sabe qué hay detrás");

    let behind = Arc::new(wallpaper::generated(96, 54));
    view.update(cx, |view, cx| view.show(behind, cx));
    redraw(cx);
    assert!(painted(cx, "control-Wifi") && painted(cx, "haze"));

    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::SystemMenu, cx));
    redraw(cx);
    assert!(painted(cx, "system-menu") && !painted(cx, "control-Wifi"));

    shell.update(cx, |shell, cx| shell.close_panels(cx));
    redraw(cx);
    assert!(!painted(cx, "system-menu") && !painted(cx, "haze"));
}

/// Con movimiento, un panel recién abierto está a medio aparecer, y acaba en su sitio.
#[gpui::test]
fn an_opening_panel_starts_faint_and_settles_whole(cx: &mut TestAppContext) {
    // Un fotograma cada centésima, como en una pantalla de 100 Hz.
    let (shell, view, cx) = open(cx, Pace::Fixed(0.01));
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::SystemMenu, cx));
    let behind = Arc::new(wallpaper::generated(96, 54));
    view.update(cx, |view, cx| view.show(behind, cx));
    let presence = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| view.presence_of(Panel::SystemMenu))
    };
    let frames = |cx: &mut VisualTestContext, count: usize| {
        for _ in 0..count {
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    };
    redraw(cx);
    assert!(presence(cx) < 0.1, "empieza sin verse: {}", presence(cx));
    assert!(painted(cx, "system-menu"), "pero ya se pinta");
    frames(cx, 10);
    assert!(
        (0.6..0.85).contains(&presence(cx)),
        "a la décima de segundo va por {}",
        presence(cx)
    );
    frames(cx, 40);
    assert_eq!(presence(cx), 1.0, "a la media décima más ya llegó");

    shell.update(cx, |shell, cx| shell.close_panels(cx));
    redraw(cx);
    frames(cx, 5);
    assert!(
        (0.2..0.6).contains(&presence(cx)),
        "se va más deprisa de lo que vino: {}",
        presence(cx)
    );
    assert!(
        painted(cx, "system-menu"),
        "y mientras se va se sigue viendo"
    );
    frames(cx, 40);
    assert_eq!(presence(cx), 0.0);
    assert!(!painted(cx, "system-menu"));
}

/// Con un panel ya abierto, el de al lado lo releva de golpe: ni uno se va fundiendo ni el otro
/// llega poco a poco.
#[gpui::test]
fn with_a_panel_open_its_neighbour_takes_over_at_once(cx: &mut TestAppContext) {
    let (shell, view, cx) = open(cx, Pace::Fixed(0.01));
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::SystemMenu, cx));
    let behind = Arc::new(wallpaper::generated(96, 54));
    view.update(cx, |view, cx| view.show(behind, cx));
    let presence = |cx: &mut VisualTestContext, panel: Panel| {
        view.read_with(cx, |view, _| view.presence_of(panel))
    };
    redraw(cx);
    for _ in 0..60 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    assert_eq!(presence(cx, Panel::SystemMenu), 1.0);

    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Workspaces, cx));
    redraw(cx);
    assert_eq!(
        (
            presence(cx, Panel::SystemMenu),
            presence(cx, Panel::Workspaces)
        ),
        (0.0, 1.0),
        "en el primer fotograma ya está el nuevo y no queda nada del anterior"
    );
    assert!(painted(cx, "spaces") && !painted(cx, "system-menu"));
}

/// Lo que se pregunta a la barra para saber si un movimiento se vio fluido: cuántos fotogramas
/// tuvo, cuánto duró y cuánto esperó el que más.
#[gpui::test]
fn a_finished_motion_leaves_its_cadence_for_whoever_asks(cx: &mut TestAppContext) {
    let (shell, view, cx) = open(cx, Pace::Fixed(0.01));
    let motion = |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.motion());
    redraw(cx);
    assert_eq!(motion(cx), None, "sin movimiento no hay nada que contar");

    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::SystemMenu, cx));
    let behind = Arc::new(wallpaper::generated(96, 54));
    view.update(cx, |view, cx| view.show(behind, cx));
    redraw(cx);
    assert_eq!(motion(cx), None, "a medio camino aún no se sabe cómo acaba");
    for _ in 0..80 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    let cadence = motion(cx).expect("el panel ya llegó");
    assert!(cadence.frames > 10, "{cadence:?}");
    assert!((cadence.worst - 0.01).abs() < 1e-6, "{cadence:?}");
    let expected = (cadence.frames - 1) as f32 * 0.01;
    assert!((cadence.span - expected).abs() < 1e-4, "{cadence:?}");
    assert!(
        cadence.busy > 0.0,
        "y lo que costó prepararlos: {cadence:?}"
    );

    // Parada no apunta nada más: lo apuntado es el último movimiento entero.
    for _ in 0..5 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    assert_eq!(motion(cx), Some(cadence));
}

/// Cambiar de idea a medio abrir no da saltos: se va desde donde iba.
#[gpui::test]
fn closing_a_panel_that_is_still_opening_starts_from_where_it_was(cx: &mut TestAppContext) {
    let (shell, view, cx) = open(cx, Pace::Fixed(0.01));
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::ControlCenter, cx));
    let behind = Arc::new(wallpaper::generated(96, 54));
    view.update(cx, |view, cx| view.show(behind, cx));
    let presence = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| view.presence_of(Panel::ControlCenter))
    };
    redraw(cx);
    for _ in 0..6 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    let halfway = presence(cx);
    assert!((0.2..0.8).contains(&halfway), "{halfway}");

    shell.update(cx, |shell, cx| shell.close_panels(cx));
    redraw(cx);
    let next = presence(cx);
    assert!(
        (next - halfway).abs() < 0.2,
        "de {halfway} a {next} en un fotograma"
    );
}

#[gpui::test]
fn resting_the_pointer_on_a_bar_item_opens_its_panel(cx: &mut TestAppContext) {
    let (shell, cx) = open_bar(cx);
    let open =
        |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.open_panels().to_vec());

    let icon = bounds(cx, "bar-control-center").center();
    cx.simulate_mouse_move(icon, None, Modifiers::none());
    redraw(cx);
    assert!(open(cx).is_empty(), "todavía no");
    wait(cx, DWELL * 2);
    assert_eq!(open(cx), [Panel::ControlCenter]);

    // Por la barra hasta el logotipo: cambia de panel al momento.
    let logo = bounds(cx, "bar-system").center();
    cx.simulate_mouse_move(logo, None, Modifiers::none());
    redraw(cx);
    assert_eq!(open(cx), [Panel::SystemMenu]);

    // Se va a una parte de la barra que no abre nada.
    cx.simulate_mouse_move(point(px(400.0), px(20.0)), None, Modifiers::none());
    redraw(cx);
    wait(cx, GRACE * 2);
    assert!(open(cx).is_empty());

    // El buscador no se abre con solo pasar.
    let search = bounds(cx, "bar-search").center();
    cx.simulate_mouse_move(search, None, Modifiers::none());
    redraw(cx);
    wait(cx, DWELL * 3);
    assert!(open(cx).is_empty());
}

#[gpui::test]
fn the_pointer_on_the_readouts_of_the_monitor_opens_it_and_a_click_pins_it(
    cx: &mut TestAppContext,
) {
    let (shell, cx) = open_bar(cx);
    let item = bounds(cx, "bar-monitor").center();
    cx.simulate_mouse_move(item, None, Modifiers::none());
    redraw(cx);
    wait(cx, DWELL * 2);
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.open_panels(), [Panel::Monitor]);
        assert_eq!(shell.hold(), Some(Hold::Hover));
        let spot = shell.monitor_spot().expect("la barra dijo dónde las pintó");
        assert!((spot - f32::from(item.x)).abs() <= 0.5);
    });
    cx.simulate_click(item, Modifiers::none());
    redraw(cx);
    shell.read_with(cx, |shell, _| assert_eq!(shell.hold(), Some(Hold::Pinned)));
    // Al irse el puntero sigue abierto: está fijo.
    cx.simulate_mouse_move(point(px(400.0), px(20.0)), None, Modifiers::none());
    redraw(cx);
    wait(cx, GRACE * 2);
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.open_panels(), [Panel::Monitor])
    });
}

#[gpui::test]
fn a_click_on_a_bar_item_pins_its_panel_and_another_click_closes_it(cx: &mut TestAppContext) {
    let (shell, cx) = open_bar(cx);
    let held = |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.hold());
    let icon = bounds(cx, "bar-control-center").center();

    // Se posa, se abre solo, y entonces llega el clic de quien iba a pulsar: lo fija.
    cx.simulate_mouse_move(icon, None, Modifiers::none());
    redraw(cx);
    wait(cx, DWELL * 2);
    assert_eq!(held(cx), Some(Hold::Hover));
    cx.simulate_click(icon, Modifiers::none());
    redraw(cx);
    assert_eq!(held(cx), Some(Hold::Pinned));

    // Fijo, no se cierra por irse.
    cx.simulate_mouse_move(point(px(400.0), px(20.0)), None, Modifiers::none());
    redraw(cx);
    wait(cx, GRACE * 2);
    assert_eq!(held(cx), Some(Hold::Pinned));

    // Otro clic en su icono lo cierra, y con el puntero aún encima no se reabre solo.
    cx.simulate_mouse_move(icon, None, Modifiers::none());
    redraw(cx);
    cx.simulate_click(icon, Modifiers::none());
    redraw(cx);
    assert_eq!(held(cx), None);
    wait(cx, DWELL * 3);
    assert_eq!(held(cx), None, "no se reabre bajo el puntero");
}

#[gpui::test]
fn a_click_on_the_empty_bar_closes_a_pinned_panel(cx: &mut TestAppContext) {
    let (shell, cx) = open_bar(cx);
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::SystemMenu, cx));
    redraw(cx);
    cx.simulate_click(point(px(400.0), px(20.0)), Modifiers::none());
    redraw(cx);
    assert!(shell.read_with(cx, |shell, _| shell.open_panels().is_empty()));
}

/// Del icono se baja al panel saliendo de la barra, que es otra ventana: sin entrar en él, el
/// panel se cierra. GPUI recordaría el puntero sobre el icono y lo daría otra vez por señalado.
#[gpui::test]
fn leaving_the_bar_window_from_an_icon_stops_aiming_at_it(cx: &mut TestAppContext) {
    let (shell, cx) = open_bar(cx);
    let open =
        |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.open_panels().to_vec());
    let icon = bounds(cx, "bar-control-center").center();
    cx.simulate_mouse_move(icon, None, Modifiers::none());
    redraw(cx);
    wait(cx, DWELL * 2);
    assert_eq!(open(cx), [Panel::ControlCenter]);

    cx.simulate_event(MouseExitEvent {
        position: icon,
        pressed_button: None,
        modifiers: Modifiers::none(),
    });
    // Repintar no lo vuelve a señalar.
    redraw(cx);
    redraw(cx);
    wait(cx, GRACE * 2);
    assert!(open(cx).is_empty(), "nadie lo sostiene ya");

    // Y al volver al mismo icono se abre otra vez.
    cx.simulate_mouse_move(icon, None, Modifiers::none());
    redraw(cx);
    wait(cx, DWELL * 2);
    assert_eq!(open(cx), [Panel::ControlCenter]);
}

/// Los espacios van en el centro de la barra: posarse en ellos abre su vista, y pulsar uno lleva
/// a él.
#[gpui::test]
fn the_spaces_in_the_bar_open_their_view_and_a_click_goes_to_one(cx: &mut TestAppContext) {
    let (shell, cx) = open_bar(cx);
    let open =
        |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.open_panels().to_vec());
    for selector in ["bar-space-1", "bar-space-3", "bar-overview"] {
        assert!(painted(cx, selector), "falta {selector}");
    }
    assert_eq!(
        bounds(cx, "bar-space-marker").origin,
        bounds(cx, "bar-space-1").origin,
        "el resalte va bajo el espacio en pantalla"
    );

    let second = bounds(cx, "bar-space-2").center();
    cx.simulate_mouse_move(second, None, Modifiers::none());
    redraw(cx);
    wait(cx, DWELL * 2);
    assert_eq!(open(cx), [Panel::Workspaces]);

    cx.simulate_click(second, Modifiers::none());
    redraw(cx);
    let active = shell.read_with(cx, |shell, _| shell.state().workspaces.active());
    assert_eq!(active, Some(2));
    assert!(
        open(cx).is_empty(),
        "elegido el espacio, su vista se cierra"
    );
    // El puntero sigue en el indicador: no se reabre sola.
    wait(cx, DWELL * 3);
    assert!(open(cx).is_empty());
}

#[gpui::test]
fn the_overview_button_pins_the_spaces_view(cx: &mut TestAppContext) {
    let (shell, cx) = open_bar(cx);
    let button = bounds(cx, "bar-overview").center();
    cx.simulate_click(button, Modifiers::none());
    redraw(cx);
    shell.read_with(cx, |shell, _| {
        assert!(shell.is_open(Panel::Workspaces));
        assert_eq!(shell.hold(), Some(Hold::Pinned));
    });
}

/// La barra le dice al escritorio a cuántos px pinta su pantalla las ventanas en la vista de los
/// espacios: de eso depende el tamaño al que se piden sus imágenes. Si la densidad de la pantalla
/// cambia, se lo vuelve a decir.
#[gpui::test]
fn the_bar_tells_how_big_its_screen_paints_the_windows(cx: &mut TestAppContext) {
    let (shell, cx) = open_bar(cx);
    let told =
        |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.windows_painted_at());
    let (size, scale) = cx.update(|window, _| (window.viewport_size(), window.scale_factor()));
    let layout = layout::layout(f32::from(size.width), f32::from(size.height));
    assert!(told(cx) > 0.0, "la barra ya se pintó y no ha dicho nada");
    assert_eq!(told(cx), layout.window_density(scale));

    cx.simulate_scale_factor_change(scale * 2.0);
    redraw(cx);
    assert_eq!(told(cx), layout.window_density(scale * 2.0));
}

/// De la fecha y la hora cuelga el centro de notificaciones: se abre con solo posarse en ellas, y
/// un clic lo deja fijo.
#[gpui::test]
fn the_clock_opens_the_notification_center(cx: &mut TestAppContext) {
    let (shell, cx) = open_bar(cx);
    let clock = bounds(cx, "bar-clock").center();
    cx.simulate_mouse_move(clock, None, Modifiers::none());
    redraw(cx);
    wait(cx, DWELL * 2);
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.open_panels(), [Panel::Notifications]);
        assert_eq!(shell.hold(), Some(Hold::Hover));
    });
    cx.simulate_click(clock, Modifiers::none());
    redraw(cx);
    shell.read_with(cx, |shell, _| assert_eq!(shell.hold(), Some(Hold::Pinned)));
}

/// El escritorio entero, como lo pone `main.rs`: la barra y la superficie de los paneles, con una
/// pantalla que se deja capturar.
fn start(cx: &mut TestAppContext) -> (Entity<Shell>, Entity<Desktop>) {
    let wallpaper = Arc::new(wallpaper::generated(96, 54));
    let mut services = Services::demo(wallpaper, Settings::default(), Appearance::Dark);
    services.screen = Arc::new(MemoryScreen::new(Some(wallpaper::generated(96, 54))));
    let (state, _) = State::read(&services);
    let shell = cx.new(|cx| Shell::new(services, state, Mode::Desktop, cx));
    let desktop = cx
        .update(|cx| Desktop::start(shell.clone(), cx))
        .expect("poner la barra");
    cx.run_until_parked();
    (shell, desktop)
}

/// El buscador se abre con el teclado, y quien pulsa su atajo sigue escribiendo: la superficie
/// que coge el teclado tiene que estar desde que se pide, no cuando llegue la captura de la
/// pantalla. Hasta que está, lo que se teclea va a la ventana que tenía el foco.
#[gpui::test]
fn the_search_surface_is_up_as_soon_as_the_search_is_asked_for(cx: &mut TestAppContext) {
    let (shell, _desktop) = start(cx);
    assert_eq!(cx.windows().len(), 2, "la barra y la de los paneles");

    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Spotlight, cx));
    // La captura la hace otro hilo, que aún no ha corrido.
    let at_once = cx.windows().len();
    cx.run_until_parked();
    assert_eq!(
        cx.windows().len(),
        3,
        "con la captura hecha, el buscador está"
    );
    assert_eq!(
        at_once, 3,
        "pedido el buscador y con la captura aún de camino, no hay superficie que coja el teclado"
    );
}

/// Desenchufar el monitor y volver a enchufarlo no deja el escritorio sin barra. Al irse la
/// pantalla el compositor cierra las capas que tenía; cuando vuelve, la barra está otra vez.
#[gpui::test]
fn the_bar_is_back_once_its_monitor_is(cx: &mut TestAppContext) {
    let (_shell, _desktop) = start(cx);
    let display = cx.update(|cx| cx.displays()[0].id());
    assert_eq!(cx.windows().len(), 2, "la barra y la de los paneles");

    for surface in cx.windows() {
        cx.update_window(surface, |_, window, _| window.remove_window())
            .expect("cerrar la capa");
    }
    cx.simulate_display_removed(display);
    cx.run_until_parked();
    assert!(cx.windows().is_empty(), "sin pantalla no hay capas");

    cx.simulate_display_added(display, None);
    cx.executor().advance_clock(Duration::from_secs(10));
    cx.run_until_parked();
    assert_eq!(
        cx.windows().len(),
        2,
        "la pantalla volvió hace diez segundos y no hay barra: cuando el compositor le cerró la \
         capa, el escritorio pidió salir y nada la repone"
    );
}

/// Si el compositor cierra la barra y su pantalla sigue ahí, la barra vuelve al momento, y de
/// las capas de antes no queda ninguna.
#[gpui::test]
fn a_bar_closed_with_its_screen_still_there_comes_back(cx: &mut TestAppContext) {
    let (shell, _desktop) = start(cx);
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::ControlCenter, cx));
    cx.run_until_parked();
    let one = cx.windows()[0];
    cx.update_window(one, |_, window, _| window.remove_window())
        .expect("cerrar la capa");
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1, "de momento solo queda la otra");
    shell.read_with(cx, |shell, _| {
        assert!(
            shell.open_panels().is_empty(),
            "sin capas no hay nada abierto"
        );
    });

    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    let back = cx.windows();
    assert_eq!(back.len(), 2, "la barra y la de los paneles");
    assert!(!back.contains(&one), "y son las nuevas");

    // Y vuelven a servir: lo que se abre se enseña.
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Spotlight, cx));
    assert_eq!(cx.windows().len(), 3, "el buscador se abre en las nuevas");
}

/// Sin pantalla el escritorio sigue en marcha: lo que se pide entonces no rompe nada, y al
/// volver la pantalla se pone todo otra vez.
#[gpui::test]
fn without_a_screen_the_desktop_keeps_running(cx: &mut TestAppContext) {
    let (shell, _desktop) = start(cx);
    let display = cx.update(|cx| cx.displays()[0].id());
    // La pantalla se va antes de que el compositor cierre nada: el escritorio quita sus capas.
    cx.simulate_display_removed(display);
    cx.run_until_parked();
    assert!(cx.windows().is_empty(), "sin pantalla no hay capas");

    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Spotlight, cx));
    cx.run_until_parked();
    assert!(cx.windows().is_empty(), "ni dónde abrir el buscador");

    cx.simulate_display_added(display, None);
    cx.run_until_parked();
    assert_eq!(
        cx.windows().len(),
        3,
        "la barra, la de los paneles y el buscador que se pidió"
    );
}

/// Con todo cerrado, el volumen que asoma hace que el escritorio mire qué hay detrás: sin eso no
/// habría cristal con que pintarlo.
#[gpui::test]
fn with_everything_closed_the_desktop_looks_behind_to_show_the_volume(cx: &mut TestAppContext) {
    let (shell, _desktop) = start(cx);
    shell.update(cx, |shell, cx| shell.nudge_volume(Nudge::Up, cx));
    cx.run_until_parked();
    let shown = cx.windows().into_iter().any(|surface| {
        let mut cx = VisualTestContext::from_window(surface, cx);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        painted(&mut cx, "hud")
    });
    assert!(shown, "el volumen cambió y ninguna superficie lo pinta");
}
