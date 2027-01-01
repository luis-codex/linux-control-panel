use super::*;

/// La superficie del buscador se pone antes de saber qué hay en pantalla. Hasta entonces no
/// pinta nada, pero lo que se teclea ya es suyo, y está en el campo cuando se pinta.
#[gpui::test]
fn the_search_takes_the_keys_before_its_glass_is_ready(cx: &mut TestAppContext) {
    let shell = shell(cx, services(), Mode::Desktop);
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Spotlight, cx));
    let view_shell = shell.clone();
    let (view, cx) = cx.add_window_view(|window, cx| {
        let size = window.viewport_size();
        let stage = (f32::from(size.width), f32::from(size.height) + BAR_HEIGHT);
        SearchView::new(view_shell, None, stage, (0.0, BAR_HEIGHT), window, cx)
    });
    redraw(cx);
    assert!(!painted(cx, "spotlight"), "sin cristal no hay qué pintar");

    cx.simulate_keystrokes("p a n");
    redraw(cx);
    shell.read_with(cx, |shell, _| assert_eq!(shell.query(), "pan"));
    assert!(!painted(cx, "spotlight"));

    let behind = Arc::new(wallpaper::generated(96, 54));
    view.update(cx, |view, cx| view.show(behind, cx));
    redraw(cx);
    assert!(painted(cx, "spotlight"), "con la captura hecha, se pinta");
    shell.read_with(cx, |shell, _| assert_eq!(shell.query(), "pan"));

    cx.simulate_keystrokes("escape");
    redraw(cx);
    shell.read_with(cx, |shell, _| assert!(shell.open_panels().is_empty()));
}
