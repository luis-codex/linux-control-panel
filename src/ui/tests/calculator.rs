use super::*;

/// La fila del resultado es una más: se pinta, hace sitio y se abre con Intro o con un clic.
#[gpui::test]
fn a_sum_shows_its_result_in_the_first_row(cx: &mut TestAppContext) {
    let desktop = Arc::new(MemoryDesktop::new(None, None));
    let mut services = services();
    services.desktop = desktop.clone();
    let (shell, cx) = open_panels(cx, services, Panel::Spotlight);
    let field_only = bounds(cx, "spotlight").size.height;

    shell.update(cx, |shell, cx| shell.type_text("12*", cx));
    redraw(cx);
    assert!(painted(cx, "hit-0") && !painted(cx, "hit-1"), "solo la web");

    shell.update(cx, |shell, cx| shell.type_text("7", cx));
    redraw(cx);
    assert!(painted(cx, "hit-0") && painted(cx, "hit-1") && !painted(cx, "hit-2"));
    assert!(bounds(cx, "spotlight").size.height > field_only);

    cx.simulate_keystrokes("enter");
    redraw(cx);
    assert_eq!(
        desktop.launched(),
        [Launch {
            command: vec!["wl-copy".to_string(), "--".to_string(), "84".to_string()],
            in_terminal: false
        }]
    );
    assert!(!painted(cx, "spotlight"));
}
