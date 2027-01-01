use super::*;

/// Lo que da cada resultado del buscador, en corto.
fn results(shell: &Entity<Shell>, cx: &mut TestAppContext) -> Vec<String> {
    shell.read_with(cx, |shell, _| {
        shell
            .hits()
            .iter()
            .map(|hit| match hit {
                Hit::Answer { result } => format!("= {result}"),
                Hit::App(app) => app.name.clone(),
                Hit::Web { query } => format!("web: {query}"),
            })
            .collect()
    })
}

#[gpui::test]
fn a_sum_typed_in_the_search_shows_its_result_as_it_is_written(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    shell.update(cx, |shell, cx| {
        shell.toggle_panel(Panel::Spotlight, cx);
        shell.type_text("6", cx);
    });
    assert_eq!(results(&shell, cx), ["web: 6"]);

    shell.update(cx, |shell, cx| shell.type_text("*", cx));
    assert_eq!(results(&shell, cx), ["web: 6*"]);

    shell.update(cx, |shell, cx| shell.type_text("7", cx));
    assert_eq!(results(&shell, cx), ["= 42", "web: 6*7"]);
    assert_eq!(shell.read_with(cx, |shell, _| shell.selected()), 0);

    // Al borrar deja de ser una cuenta.
    shell.update(cx, |shell, cx| shell.erase(cx));
    assert_eq!(results(&shell, cx), ["web: 6*"]);
}

/// Intro sobre el resultado se lo lleva al portapapeles y cierra el buscador.
#[gpui::test]
fn opening_the_result_of_a_sum_copies_it(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    shell.update(cx, |shell, cx| {
        shell.toggle_panel(Panel::Spotlight, cx);
        shell.type_text("10/4", cx);
        shell.open_selected(cx);
    });
    cx.run_until_parked();

    assert_eq!(
        rig.desktop.launched(),
        [Launch {
            command: vec!["wl-copy".to_string(), "--".to_string(), "2.5".to_string()],
            in_terminal: false
        }]
    );
    assert!(shell.read_with(cx, |shell, _| shell.open_panels().is_empty()));
}
