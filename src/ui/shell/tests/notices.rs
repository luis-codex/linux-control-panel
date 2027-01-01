//! Los avisos: qué asoma, qué se guarda y qué se les cuenta a las aplicaciones.

use std::time::{Duration, Instant};

use super::*;
use crate::domain::memory::Reply;
use crate::domain::notifications::{
    AFTER_HOVER, Action, Message, Notice, NotificationsPort, Reason, Timeout, Urgency,
};

/// Lo que asoma un aviso que no pide otra cosa.
const STAY: Duration = Duration::from_secs(5);
const A_MOMENT: Duration = Duration::from_millis(100);

fn message(summary: &str) -> Message {
    Message {
        app: "Mensajes".to_string(),
        summary: summary.to_string(),
        ..Message::default()
    }
}

fn with_actions(summary: &str, keys: &[&str]) -> Message {
    Message {
        actions: keys
            .iter()
            .map(|key| Action {
                key: key.to_string(),
                label: key.to_string(),
            })
            .collect(),
        ..message(summary)
    }
}

/// Los números de lo que asoma y de lo que guarda el centro, del más nuevo al más viejo.
fn showing(cx: &mut TestAppContext, shell: &Entity<Shell>) -> (Vec<u32>, Vec<u32>) {
    shell.read_with(cx, |shell, _| {
        let ids = |notices: &[Notice]| notices.iter().map(|notice| notice.id).collect();
        (ids(shell.center().banners()), ids(shell.center().notices()))
    })
}

fn wait(cx: &mut TestAppContext, time: Duration) {
    cx.executor().advance_clock(time);
    cx.run_until_parked();
}

/// Una aplicación manda un aviso y el escritorio se entera.
fn post(cx: &mut TestAppContext, rig: &Rig, message: Message) -> u32 {
    let id = rig.notifications.post(message);
    wait(cx, SETTLE);
    id
}

#[gpui::test]
fn what_arrived_before_starting_is_kept_without_peeking(cx: &mut TestAppContext) {
    let rig = Rig::new();
    rig.notifications.post(message("uno"));
    rig.notifications.post(message("dos"));
    let shell = start(cx, rig.services(), Mode::Desktop);
    assert_eq!(showing(cx, &shell), (vec![], vec![2, 1]));
}

#[gpui::test]
fn a_notice_peeks_for_a_while_and_stays_in_the_center(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    post(cx, &rig, message("hola"));
    assert_eq!(showing(cx, &shell), (vec![1], vec![1]));
    wait(cx, STAY - SETTLE - A_MOMENT);
    assert_eq!(showing(cx, &shell).0, vec![1], "aún no es la hora");
    wait(cx, SETTLE + 2 * A_MOMENT);
    assert_eq!(showing(cx, &shell), (vec![], vec![1]));
    // Sigue guardado: a su aplicación no hay nada que contarle.
    assert_eq!(rig.notifications.closures(), vec![]);
}

#[gpui::test]
fn a_notice_that_is_not_kept_is_told_that_it_expired(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    let passing = Message {
        transient: true,
        ..message("de paso")
    };
    post(cx, &rig, passing);
    assert_eq!(showing(cx, &shell), (vec![1], vec![]));
    wait(cx, STAY + A_MOMENT);
    assert_eq!(showing(cx, &shell), (vec![], vec![]));
    assert_eq!(rig.notifications.closures(), vec![(1, Reason::Expired)]);
}

#[gpui::test]
fn a_notice_stays_as_long_as_it_asks_and_the_urgent_until_someone_looks(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    let slow = Message {
        timeout: Timeout::After(Duration::from_secs(8)),
        ..message("despacio")
    };
    let urgent = Message {
        urgency: Urgency::Critical,
        ..message("batería baja")
    };
    post(cx, &rig, slow);
    post(cx, &rig, urgent);
    wait(cx, Duration::from_secs(7));
    assert_eq!(showing(cx, &shell).0, vec![2, 1]);
    wait(cx, Duration::from_secs(2));
    assert_eq!(showing(cx, &shell).0, vec![2]);
    wait(cx, Duration::from_secs(600));
    assert_eq!(showing(cx, &shell).0, vec![2], "lo urgente no se va solo");
}

#[gpui::test]
fn do_not_disturb_keeps_notices_out_of_sight_except_the_urgent(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    shell.update(cx, |shell, cx| shell.set_quiet(true, cx));
    post(cx, &rig, message("luego"));
    assert_eq!(showing(cx, &shell), (vec![], vec![1]));
    let urgent = Message {
        urgency: Urgency::Critical,
        ..message("ya")
    };
    post(cx, &rig, urgent);
    assert_eq!(showing(cx, &shell), (vec![2], vec![2, 1]));

    shell.update(cx, |shell, cx| shell.set_quiet(false, cx));
    post(cx, &rig, message("ahora sí"));
    assert_eq!(showing(cx, &shell).0, vec![3, 2]);
}

#[gpui::test]
fn a_banner_under_the_pointer_does_not_leave(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    post(cx, &rig, message("léeme"));
    wait(cx, Duration::from_secs(4));
    shell.update(cx, |shell, cx| shell.hold_banner(1, true, cx));
    wait(cx, Duration::from_secs(60));
    assert_eq!(
        showing(cx, &shell).0,
        vec![1],
        "con el puntero encima espera"
    );

    shell.update(cx, |shell, cx| shell.hold_banner(1, false, cx));
    wait(cx, AFTER_HOVER - A_MOMENT);
    assert_eq!(showing(cx, &shell).0, vec![1]);
    wait(cx, 2 * A_MOMENT);
    assert_eq!(showing(cx, &shell), (vec![], vec![1]));
}

/// Con el centro abierto los avisos se ven llegar ahí: bajo la barra no asoma nada.
#[gpui::test]
fn opening_the_center_takes_the_banners_in(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    post(cx, &rig, message("uno"));
    assert_eq!(showing(cx, &shell).0, vec![1]);

    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Notifications, cx));
    assert_eq!(showing(cx, &shell), (vec![], vec![1]));
    post(cx, &rig, message("dos"));
    assert_eq!(showing(cx, &shell), (vec![], vec![2, 1]));
    // Lo que no se guarda y tampoco puede asomar no llegó a verse: se le cuenta.
    let passing = Message {
        transient: true,
        ..message("de paso")
    };
    post(cx, &rig, passing);
    assert_eq!(rig.notifications.closures(), vec![(3, Reason::Expired)]);
}

#[gpui::test]
fn removing_a_notice_tells_its_application(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    post(cx, &rig, message("uno"));
    post(cx, &rig, message("dos"));
    shell.update(cx, |shell, cx| shell.dismiss_notice(1, cx));
    cx.run_until_parked();
    assert_eq!(showing(cx, &shell), (vec![2], vec![2]));
    assert_eq!(rig.notifications.closures(), vec![(1, Reason::Dismissed)]);
    // Uno que no está no cuenta nada.
    shell.update(cx, |shell, cx| shell.dismiss_notice(9, cx));
    cx.run_until_parked();
    assert_eq!(rig.notifications.closures().len(), 1);
}

#[gpui::test]
fn pressing_a_notice_runs_what_its_application_expects_and_closes_the_center(
    cx: &mut TestAppContext,
) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    post(cx, &rig, with_actions("con acción", &["default", "reply"]));
    post(cx, &rig, message("sin acción"));
    shell.update(cx, |shell, cx| {
        shell.toggle_panel(Panel::Notifications, cx);
        shell.open_notice(2, cx);
    });
    cx.run_until_parked();
    // Sin nada que abrir, pulsarlo es quitarlo: el centro sigue abierto.
    assert_eq!(rig.notifications.invocations(), vec![]);
    assert_eq!(rig.notifications.closures(), vec![(2, Reason::Dismissed)]);
    shell.read_with(cx, |shell, _| assert!(shell.is_open(Panel::Notifications)));

    shell.update(cx, |shell, cx| shell.open_notice(1, cx));
    cx.run_until_parked();
    assert_eq!(
        rig.notifications.invocations(),
        vec![(1, "default".to_string())]
    );
    assert_eq!(
        rig.notifications.closures(),
        vec![(2, Reason::Dismissed), (1, Reason::Dismissed)]
    );
    assert_eq!(showing(cx, &shell), (vec![], vec![]));
    shell.read_with(cx, |shell, _| assert!(shell.open_panels().is_empty()));
}

#[gpui::test]
fn choosing_a_button_tells_the_application_which(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    post(cx, &rig, with_actions("actualizar", &["install", "later"]));
    shell.update(cx, |shell, cx| shell.invoke_notice(1, "later", cx));
    cx.run_until_parked();
    assert_eq!(
        rig.notifications.invocations(),
        vec![(1, "later".to_string())]
    );
    assert_eq!(rig.notifications.closures(), vec![(1, Reason::Dismissed)]);
    assert_eq!(showing(cx, &shell), (vec![], vec![]));
}

/// Primero la acción y después el cierre: quien espera la respuesta a su aviso deja de escuchar
/// en cuanto se le dice que se cerró. Se prueba con las tareas en muchos órdenes distintos.
#[gpui::test(iterations = 40)]
fn the_application_hears_everything_in_the_order_it_happened(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    post(cx, &rig, with_actions("actualizar", &["install"]));
    post(cx, &rig, message("otro"));
    shell.update(cx, |shell, cx| {
        shell.invoke_notice(1, "install", cx);
        shell.dismiss_notice(2, cx);
    });
    cx.run_until_parked();
    assert_eq!(
        rig.notifications.replies(),
        vec![
            Reply::Invoked(1, "install".to_string()),
            Reply::Closed(1, Reason::Dismissed),
            Reply::Closed(2, Reason::Dismissed),
        ]
    );
}

/// Atender un aviso que asoma no tiene que ver con el centro: después se abre como siempre.
#[gpui::test]
fn acting_on_a_banner_does_not_keep_the_center_from_opening(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    post(cx, &rig, with_actions("actualizar", &["install"]));
    shell.update(cx, |shell, cx| shell.invoke_notice(1, "install", cx));
    shell.update(cx, |shell, cx| {
        shell.aim("bar-clock", Panel::Notifications, true, cx)
    });
    wait(cx, DWELL * 2);
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.open_panels(), [Panel::Notifications]);
    });
}

#[gpui::test]
fn clearing_the_center_closes_everything(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    for summary in ["uno", "dos", "tres"] {
        post(cx, &rig, message(summary));
    }
    shell.update(cx, |shell, cx| shell.clear_notices(cx));
    cx.run_until_parked();
    assert_eq!(showing(cx, &shell), (vec![], vec![]));
    let mut closed = rig.notifications.closures();
    closed.sort_by_key(|(id, _)| *id);
    assert_eq!(
        closed,
        vec![
            (1, Reason::Dismissed),
            (2, Reason::Dismissed),
            (3, Reason::Dismissed)
        ]
    );
}

#[gpui::test]
fn an_application_can_update_or_withdraw_its_notice(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    post(cx, &rig, message("descargando"));
    post(cx, &rig, message("otro"));
    rig.notifications.replace(1, message("descargado"));
    wait(cx, SETTLE);
    shell.read_with(cx, |shell, _| {
        let center = shell.center();
        let summaries = |notices: &[Notice]| -> Vec<String> {
            let summary = |notice: &Notice| notice.message.summary.clone();
            notices.iter().map(summary).collect()
        };
        // Lo último que pasó sube en el centro; bajo la barra, cada aviso sigue en su sitio.
        assert_eq!(summaries(center.notices()), ["descargado", "otro"]);
        assert_eq!(summaries(center.banners()), ["otro", "descargado"]);
    });

    rig.notifications.withdraw(1);
    wait(cx, SETTLE);
    assert_eq!(showing(cx, &shell), (vec![2], vec![2]));
    // Quien lo retira ya lo sabe.
    assert_eq!(rig.notifications.closures(), vec![]);
}

/// El cristal de lo que asoma se fabricó con el espacio anterior.
#[gpui::test]
fn another_space_on_screen_takes_the_banners_away(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    post(cx, &rig, message("uno"));
    rig.workspaces.put(demo::workspaces().switched_to(2));
    wait(cx, SETTLE);
    assert_eq!(showing(cx, &shell), (vec![], vec![1]));
}

/// A quien pinta se le avisa cuando cambia lo que asoma, y solo entonces.
#[gpui::test]
fn whoever_paints_hears_when_the_banners_change(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    let heard = Arc::new(Mutex::new(0));
    let counter = heard.clone();
    let _subscription = cx.update(|cx| {
        cx.subscribe(&shell, move |_, event: &ShellEvent, _| {
            if matches!(event, ShellEvent::PeeksChanged) {
                *counter.lock().expect("contador") += 1;
            }
        })
    });
    let count = || *heard.lock().expect("contador");
    post(cx, &rig, message("uno"));
    assert_eq!(count(), 1);
    shell.update(cx, |shell, cx| shell.set_quiet(true, cx));
    post(cx, &rig, message("dos"));
    assert_eq!(count(), 1, "guardado sin asomar: nada cambia bajo la barra");
    wait(cx, STAY);
    assert_eq!(count(), 2, "y al recogerse el primero");
}

/// Otro programa atiende ya las notificaciones.
struct TakenNotifications;

impl NotificationsPort for TakenNotifications {
    fn watch(&self, _: Changed) -> Result<Watch, ServiceError> {
        Err(ServiceError::Failed {
            command: "org.freedesktop.Notifications".to_string(),
            detail: "ya atiende las notificaciones otro programa".to_string(),
        })
    }

    fn take(&self) -> Vec<crate::domain::notifications::Event> {
        Vec::new()
    }

    fn closed(&self, _: u32, _: Reason) -> Result<(), ServiceError> {
        Ok(())
    }

    fn invoked(&self, _: u32, _: &str) -> Result<(), ServiceError> {
        Ok(())
    }
}

#[gpui::test]
fn the_center_says_why_when_notices_cannot_arrive(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    shell.read_with(cx, |shell, _| assert_eq!(shell.center_note(), None));

    let mut services = Rig::new().services();
    services.notifications = Arc::new(TakenNotifications);
    let (state, _) = State::read(&services);
    let shell = cx.new(|cx| Shell::new(services, state, Mode::Desktop, cx));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| {
        assert_eq!(
            shell.center_note().as_deref(),
            Some("ya atiende las notificaciones otro programa")
        );
    });
}

/// Un aviso, traiga el texto que traiga, no puede parar la barra: su texto se prepara en el hilo
/// que pinta. Aquí, un cuarto de mebibyte de «<» sin cerrar.
#[gpui::test]
fn a_notice_with_a_huge_body_does_not_stop_the_desktop(cx: &mut TestAppContext) {
    const BODY: usize = 256 * 1024;
    // Texto corriente de ese tamaño se prepara en uno o dos milisegundos.
    const ENOUGH: Duration = Duration::from_millis(200);
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    let huge = Message {
        body: "<".repeat(BODY),
        ..message("enorme")
    };
    let started = Instant::now();
    post(cx, &rig, huge);
    let took = started.elapsed();
    assert_eq!(showing(cx, &shell), (vec![1], vec![1]));
    assert!(
        took < ENOUGH,
        "la barra estuvo parada {took:?} con un aviso de {} KiB",
        BODY / 1024
    );
}

/// Con el puntero encima no se va, tampoco cuando su aplicación manda una versión nueva.
#[gpui::test]
fn a_new_version_of_a_banner_under_the_pointer_does_not_leave(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    post(cx, &rig, message("descargando"));
    shell.update(cx, |shell, cx| shell.hold_banner(1, true, cx));
    wait(cx, Duration::from_secs(60));
    assert_eq!(
        showing(cx, &shell).0,
        vec![1],
        "con el puntero encima espera"
    );

    // Su aplicación lo pone al día, y el puntero no se ha movido de encima.
    rig.notifications.replace(1, message("descargado"));
    wait(cx, SETTLE);
    wait(cx, Duration::from_secs(60));
    assert_eq!(showing(cx, &shell).0, vec![1], "sigue bajo el puntero");

    // Al soltarlo se va como siempre.
    shell.update(cx, |shell, cx| shell.hold_banner(1, false, cx));
    wait(cx, AFTER_HOVER + A_MOMENT);
    assert_eq!(showing(cx, &shell), (vec![], vec![1]));
}
