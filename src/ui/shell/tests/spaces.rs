use super::*;

/// Unos espacios de los que el escritorio no deja salir.
struct StuckSpaces;

impl WorkspacesPort for StuckSpaces {
    fn read(&self) -> Result<Workspaces, ServiceError> {
        Ok(demo::workspaces())
    }

    fn switch(&self, _: u32) -> Result<(), ServiceError> {
        Err(ServiceError::Missing("hyprctl".to_string()))
    }

    fn watch(&self, _: Changed) -> Result<Watch, ServiceError> {
        Ok(Watch::idle())
    }
}

#[gpui::test]
fn going_to_a_space_marks_it_at_once_and_asks_the_desktop(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    shell.update(cx, |shell, cx| {
        shell.toggle_panel(Panel::ControlCenter, cx);
        shell.switch_workspace(3, cx);
        // Sin esperar al escritorio. Y lo que colgaba se fabricó con el espacio anterior.
        assert_eq!(shell.state().workspaces.active(), Some(3));
        assert!(shell.open_panels().is_empty());
    });
    cx.run_until_parked();
    let asked = rig.workspaces.read().expect("está en memoria");
    assert_eq!((asked.active(), space(&shell, cx)), (Some(3), Some(3)));
}

/// Si el escritorio no lo hace, el indicador vuelve a decir la verdad.
#[gpui::test]
fn a_space_the_desktop_refuses_does_not_stay_marked(cx: &mut TestAppContext) {
    let mut services = Rig::new().services();
    services.workspaces = Arc::new(StuckSpaces);
    let shell = start(cx, services, Mode::Desktop);
    shell.update(cx, |shell, cx| shell.switch_workspace(2, cx));
    assert_eq!(space(&shell, cx), Some(2));
    cx.run_until_parked();
    assert_eq!(space(&shell, cx), Some(1));
}

/// Cambiar de espacio con el teclado también mueve la marca y cierra lo que colgaba.
#[gpui::test]
fn a_space_change_from_outside_moves_the_mark_and_closes_what_hangs(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::SystemMenu, cx));
    rig.workspaces.put(demo::workspaces().switched_to(2));
    cx.executor().advance_clock(SETTLE);
    cx.run_until_parked();
    assert_eq!(space(&shell, cx), Some(2));
    shell.read_with(cx, |shell, _| assert!(shell.open_panels().is_empty()));
}
