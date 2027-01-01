//! Los grupos de avisos del centro: cuándo están desplegados y qué se quita con ellos.

use super::*;
use crate::domain::notifications::{Message, Reason, Row};

fn from(app: &str, summary: &str) -> Message {
    Message {
        app: app.to_string(),
        summary: summary.to_string(),
        ..Message::default()
    }
}

/// Qué renglones enseña el centro: de cada uno, qué es y el número de su aviso o cuántos lleva
/// detrás.
fn rows(cx: &mut TestAppContext, shell: &Entity<Shell>) -> Vec<(&'static str, u32)> {
    shell.read_with(cx, |shell, _| {
        shell
            .center_rows()
            .iter()
            .map(|row| match row {
                Row::Head(_) => ("cabecera", 0),
                Row::Card(notice) => ("aviso", notice.id),
                Row::Top(notice, _) => ("encima", notice.id),
                Row::Pile(_, behind) => ("detrás", *behind as u32),
            })
            .collect()
    })
}

/// Tres avisos de una aplicación y, después, uno de otra.
fn grouped(cx: &mut TestAppContext) -> (Rig, Entity<Shell>) {
    let rig = Rig::new();
    for summary in ["uno", "dos", "tres"] {
        rig.notifications.post(from("Chat", summary));
    }
    rig.notifications.post(from("Correo", "suelto"));
    let shell = start(cx, rig.services(), Mode::Desktop);
    (rig, shell)
}

#[gpui::test]
fn a_group_stays_unfolded_only_while_the_center_is_open(cx: &mut TestAppContext) {
    let (_rig, shell) = grouped(cx);
    let folded = [("aviso", 4), ("encima", 3), ("detrás", 2)];
    assert_eq!(rows(cx, &shell), folded);

    shell.update(cx, |shell, cx| {
        shell.toggle_panel(Panel::Notifications, cx);
        shell.unfold_around(3, cx);
    });
    assert_eq!(
        rows(cx, &shell),
        [
            ("aviso", 4),
            ("cabecera", 0),
            ("aviso", 3),
            ("aviso", 2),
            ("aviso", 1)
        ]
    );
    // Uno que va suelto no despliega nada.
    shell.update(cx, |shell, cx| shell.unfold_around(4, cx));
    assert_eq!(rows(cx, &shell).len(), 5);

    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Notifications, cx));
    cx.run_until_parked();
    assert_eq!(rows(cx, &shell), folded, "al cerrarse vuelve a plegarse");
}

#[gpui::test]
fn clearing_a_group_tells_the_application_of_each_notice(cx: &mut TestAppContext) {
    let (rig, shell) = grouped(cx);
    shell.update(cx, |shell, cx| shell.clear_around(2, cx));
    cx.run_until_parked();
    assert_eq!(rows(cx, &shell), [("aviso", 4)]);
    let mut closed = rig.notifications.closures();
    closed.sort_by_key(|(id, _)| *id);
    assert_eq!(
        closed,
        [1, 2, 3].map(|id| (id, Reason::Dismissed)),
        "los tres de su grupo, y solo esos"
    );
}

/// Un grupo que se queda en un aviso deja de serlo: si luego llega otro, empieza plegado.
#[gpui::test]
fn a_group_left_with_one_notice_starts_folded_next_time(cx: &mut TestAppContext) {
    let (rig, shell) = grouped(cx);
    shell.update(cx, |shell, cx| {
        shell.toggle_panel(Panel::Notifications, cx);
        shell.unfold_group("Chat", true, cx);
        shell.dismiss_notice(3, cx);
    });
    assert_eq!(
        rows(cx, &shell),
        [("aviso", 4), ("cabecera", 0), ("aviso", 2), ("aviso", 1)],
        "con dos sigue desplegado"
    );
    shell.update(cx, |shell, cx| shell.dismiss_notice(2, cx));
    assert_eq!(rows(cx, &shell), [("aviso", 4), ("aviso", 1)]);

    rig.notifications.post(from("Chat", "otro"));
    cx.executor().advance_clock(SETTLE);
    cx.run_until_parked();
    assert_eq!(
        rows(cx, &shell),
        [("encima", 5), ("detrás", 1), ("aviso", 4)]
    );
}
