//! Los avisos en pantalla: las tarjetas, su centro y lo que asoma bajo la barra.

use std::time::Duration;

use super::*;
use crate::domain::layout::{CALENDAR, GROUP_HEAD, NOTICE_GAP, PILE_STEP, calendar_top};
use crate::domain::memory::MemoryNotifications;
use crate::domain::notifications::{AFTER_HOVER, Action, DEFAULT_ACTION, Message, Reason};

/// Lo que tarda el escritorio en leer un aviso recién llegado, con margen.
const ARRIVE: Duration = Duration::from_millis(100);
/// Alto de una tarjeta sin cuerpo ni botones.
const PLAIN: f32 = 60.0;

/// Un aviso de una aplicación que solo manda ese: en el centro va suelto.
fn message(summary: &str, keys: &[&str]) -> Message {
    from(&format!("App de {summary}"), summary, keys)
}

/// Un aviso de `app`: con otro de la misma, en el centro van juntos.
fn from(app: &str, summary: &str, keys: &[&str]) -> Message {
    Message {
        app: app.to_string(),
        summary: summary.to_string(),
        actions: keys
            .iter()
            .map(|key| Action {
                key: key.to_string(),
                label: key.to_string(),
            })
            .collect(),
        ..Message::default()
    }
}

/// Los servicios de la demostración, con sus avisos a mano.
fn with_feed(waiting: Vec<Message>) -> (Services, Arc<MemoryNotifications>) {
    let mut services = services();
    let feed = Arc::new(MemoryNotifications::new(waiting));
    services.notifications = feed.clone();
    (services, feed)
}

fn top(cx: &mut VisualTestContext, selector: &'static str) -> f32 {
    f32::from(bounds(cx, selector).top())
}

/// La geometría de la pantalla que tiene debajo la superficie de los paneles.
fn stage(cx: &mut VisualTestContext) -> layout::Layout {
    let size = cx.update(|window, _| window.viewport_size());
    layout::layout(f32::from(size.width), f32::from(size.height) + BAR_HEIGHT)
}

#[gpui::test]
fn the_center_lists_what_it_keeps_with_the_newest_on_top(cx: &mut TestAppContext) {
    let waiting = ["uno", "dos", "tres"].map(|summary| message(summary, &[]));
    let (services, _feed) = with_feed(waiting.to_vec());
    let (_shell, cx) = open_panels(cx, services, Panel::Notifications);
    for selector in [
        "center-title",
        "center-haze",
        "center-clear",
        "notice-1",
        "notice-2",
        "notice-3",
        "center-calendar",
        "calendar-today",
    ] {
        assert!(painted(cx, selector), "falta {selector}");
    }
    assert!(!painted(cx, "center-empty"));
    let rows = 3.0 * PLAIN + 2.0 * NOTICE_GAP;
    let place = stage(cx).center(calendar_top(rows) + CALENDAR);
    // La superficie empieza bajo la barra.
    let head = bounds(cx, "center-title");
    assert_eq!(
        (f32::from(head.left()), f32::from(head.top())),
        (place.head.x, place.head.y - BAR_HEIGHT)
    );
    // El botón que lo vacía va al final de ese renglón.
    assert_eq!(
        f32::from(bounds(cx, "center-clear").right()),
        place.head.right()
    );
    assert_eq!(top(cx, "notice-3"), place.list.y - BAR_HEIGHT);
    // El calendario va bajo el último aviso, a la izquierda.
    let calendar = bounds(cx, "center-calendar");
    assert_eq!(
        (f32::from(calendar.left()), f32::from(calendar.top())),
        (place.list.x, place.list.y + calendar_top(rows) - BAR_HEIGHT)
    );
    assert_eq!(
        (
            f32::from(calendar.size.width),
            f32::from(calendar.size.height)
        ),
        (CALENDAR, CALENDAR)
    );
    assert_eq!(
        top(cx, "notice-2"),
        top(cx, "notice-3") + PLAIN + NOTICE_GAP
    );
    assert_eq!(
        top(cx, "notice-1"),
        top(cx, "notice-2") + PLAIN + NOTICE_GAP
    );
}

#[gpui::test]
fn the_cross_of_a_card_removes_it_and_the_ones_below_move_up(cx: &mut TestAppContext) {
    let waiting = ["uno", "dos", "tres"].map(|summary| message(summary, &[]));
    let (services, feed) = with_feed(waiting.to_vec());
    let (_shell, cx) = open_panels(cx, services, Panel::Notifications);
    let second = top(cx, "notice-2");
    click(cx, "notice-close-2");
    assert!(!painted(cx, "notice-2"));
    assert_eq!(top(cx, "notice-1"), second);
    assert_eq!(feed.closures(), vec![(2, Reason::Dismissed)]);
    assert_eq!(feed.invocations(), vec![], "quitarlo no es abrirlo");
}

#[gpui::test]
fn pressing_a_card_does_what_its_application_expects(cx: &mut TestAppContext) {
    let waiting = vec![message("abrir", &[DEFAULT_ACTION]), message("nada", &[])];
    let (services, feed) = with_feed(waiting);
    let (shell, cx) = open_panels(cx, services, Panel::Notifications);
    // Sin nada que abrir, pulsarlo es quitarlo: el centro sigue ahí.
    click(cx, "notice-2");
    assert_eq!(feed.invocations(), vec![]);
    assert!(painted(cx, "center-title") && !painted(cx, "notice-2"));

    click(cx, "notice-1");
    assert_eq!(feed.invocations(), vec![(1, DEFAULT_ACTION.to_string())]);
    assert_eq!(
        feed.closures(),
        vec![(2, Reason::Dismissed), (1, Reason::Dismissed)]
    );
    // Lo que abra la acción va delante: el centro se cierra.
    shell.read_with(cx, |shell, _| assert!(shell.open_panels().is_empty()));
    assert!(!painted(cx, "center-title"));
}

#[gpui::test]
fn a_button_of_a_card_tells_its_application_which_one(cx: &mut TestAppContext) {
    let (services, feed) = with_feed(vec![message("actualizar", &["install", "later"])]);
    let (_shell, cx) = open_panels(cx, services, Panel::Notifications);
    assert!(painted(cx, "notice-action-1-install"));
    click(cx, "notice-action-1-later");
    assert_eq!(feed.invocations(), vec![(1, "later".to_string())]);
    assert!(!painted(cx, "notice-1"));
}

#[gpui::test]
fn clearing_the_center_leaves_it_saying_there_is_nothing(cx: &mut TestAppContext) {
    let (services, feed) = with_feed(vec![message("uno", &[]), message("dos", &[])]);
    let (_shell, cx) = open_panels(cx, services, Panel::Notifications);
    click(cx, "center-clear");
    assert!(painted(cx, "center-empty") && !painted(cx, "center-title"));
    assert!(!painted(cx, "center-clear") && !painted(cx, "notice-1") && !painted(cx, "notice-2"));
    assert_eq!(feed.closures().len(), 2);
    // Lo que dice que no hay va suelto donde iba el título, y el calendario sube a su lado.
    let place = stage(cx).center(CALENDAR);
    assert_eq!(top(cx, "center-empty"), place.head.y - BAR_HEIGHT);
    assert_eq!(top(cx, "center-calendar"), place.list.y - BAR_HEIGHT);
}

/// Los avisos de una misma aplicación van juntos: se ve el último y los demás asoman por
/// debajo. Pulsarlo los despliega, que no es abrirlo ni quitarlo.
#[gpui::test]
fn notices_of_one_application_pile_up_and_unfold_when_pressed(cx: &mut TestAppContext) {
    let waiting = vec![
        from("Chat", "uno", &[DEFAULT_ACTION]),
        from("Chat", "dos", &[DEFAULT_ACTION]),
        from("Chat", "tres", &[DEFAULT_ACTION]),
        message("suelto", &[]),
    ];
    let (services, feed) = with_feed(waiting);
    let (_shell, cx) = open_panels(cx, services, Panel::Notifications);
    let piled = |cx: &mut VisualTestContext| {
        painted(cx, "pile-Chat") && !painted(cx, "notice-2") && !painted(cx, "group-Chat")
    };
    assert!(painted(cx, "notice-4") && painted(cx, "notice-3") && piled(cx));
    assert_eq!(
        top(cx, "notice-3"),
        top(cx, "notice-4") + PLAIN + NOTICE_GAP
    );
    // Asoman dos por debajo del que se ve.
    let pile = bounds(cx, "pile-Chat");
    assert_eq!(
        pile.bottom(),
        bounds(cx, "notice-3").bottom() + px(2.0 * PILE_STEP)
    );
    let rows = 2.0 * PLAIN + NOTICE_GAP + 2.0 * PILE_STEP;
    let list = stage(cx).center(calendar_top(rows) + CALENDAR).list;
    assert_eq!(
        top(cx, "center-calendar"),
        list.y + calendar_top(rows) - BAR_HEIGHT
    );

    click(cx, "notice-3");
    for selector in [
        "group-Chat",
        "group-fold-Chat",
        "group-clear-Chat",
        "notice-3",
        "notice-2",
        "notice-1",
    ] {
        assert!(painted(cx, selector), "falta {selector}");
    }
    assert!(!painted(cx, "pile-Chat"));
    assert_eq!(
        top(cx, "notice-3"),
        top(cx, "group-Chat") + GROUP_HEAD + NOTICE_GAP
    );
    assert_eq!(
        top(cx, "notice-1"),
        top(cx, "notice-3") + 2.0 * (PLAIN + NOTICE_GAP)
    );
    assert_eq!(feed.invocations(), vec![], "desplegar no es abrir");
    assert_eq!(feed.closures(), vec![], "ni quitar");

    click(cx, "group-fold-Chat");
    assert!(piled(cx));
    // Lo que asoma por debajo también lo despliega.
    cx.simulate_click(
        point(pile.center().x, pile.bottom() - px(3.0)),
        Modifiers::none(),
    );
    redraw(cx);
    assert!(painted(cx, "group-Chat") && painted(cx, "notice-1"));

    // Desplegado, cada aviso es uno más: se abre o se quita por separado.
    click(cx, "notice-close-2");
    assert_eq!(feed.closures(), vec![(2, Reason::Dismissed)]);
    assert!(painted(cx, "group-Chat") && painted(cx, "notice-1"));
}

#[gpui::test]
fn a_whole_group_goes_with_its_cross_folded_or_not(cx: &mut TestAppContext) {
    let chat = |summary: &str| from("Chat", summary, &[]);
    let waiting = vec![chat("uno"), chat("dos"), message("suelto", &[])];
    let (services, feed) = with_feed(waiting.clone());
    let (_shell, cx) = open_panels(cx, services, Panel::Notifications);
    // Plegado, el aspa del que se ve se los lleva todos.
    click(cx, "notice-close-2");
    let mut closed = feed.closures();
    closed.sort_by_key(|(id, _)| *id);
    assert_eq!(closed, vec![(1, Reason::Dismissed), (2, Reason::Dismissed)]);
    assert!(painted(cx, "notice-3") && !painted(cx, "notice-2") && !painted(cx, "pile-Chat"));
}

#[gpui::test]
fn the_cross_of_an_unfolded_group_takes_all_its_notices(cx: &mut TestAppContext) {
    let chat = |summary: &str| from("Chat", summary, &[]);
    let (services, feed) = with_feed(vec![chat("uno"), chat("dos"), message("suelto", &[])]);
    let (_shell, cx) = open_panels(cx, services, Panel::Notifications);
    click(cx, "notice-2");
    click(cx, "group-clear-Chat");
    assert_eq!(feed.closures().len(), 2);
    assert!(painted(cx, "notice-3"));
    assert!(!painted(cx, "group-Chat") && !painted(cx, "notice-1") && !painted(cx, "notice-2"));
}

/// «No molestar» es un control más del panel. En la demostración se ven el panel y la barra a
/// la vez.
#[gpui::test]
fn do_not_disturb_is_a_control_of_the_panel_and_shows_by_the_clock(cx: &mut TestAppContext) {
    let (shell, cx) = open_demo(cx, services());
    let quiet =
        |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.center().is_quiet());
    assert!(painted(cx, "bar-clock") && !painted(cx, "bar-quiet"));
    click(cx, "control-Quiet");
    assert!(quiet(cx) && painted(cx, "bar-quiet"));
    // Su disco hace lo mismo que el resto de la pieza.
    click(cx, "toggle-Quiet");
    assert!(!quiet(cx) && !painted(cx, "bar-quiet"));
}

/// La superficie de los paneles del escritorio sin nada abierto. Como en pantalla, lo que hay
/// detrás le llega cuando hay algo que enseñar: aquí, con `show`.
fn open_surface(
    cx: &mut TestAppContext,
    services: Services,
) -> (Entity<Shell>, Entity<HangingView>, &mut VisualTestContext) {
    let shell = shell(cx, services, Mode::Desktop);
    let view_shell = shell.clone();
    let (view, cx) = cx.add_window_view(|window, cx| {
        let size = window.viewport_size();
        let stage = (f32::from(size.width), f32::from(size.height) + BAR_HEIGHT);
        HangingView::new(
            view_shell,
            stage,
            (0.0, BAR_HEIGHT),
            Pace::Still,
            window,
            cx,
        )
    });
    redraw(cx);
    (shell, view, cx)
}

/// Una aplicación manda un aviso y el escritorio lo enseña.
fn arrive(
    cx: &mut VisualTestContext,
    feed: &MemoryNotifications,
    view: &Entity<HangingView>,
    message: Message,
) {
    feed.post(message);
    cx.executor().advance_clock(ARRIVE);
    cx.run_until_parked();
    let behind = Arc::new(wallpaper::generated(96, 54));
    view.update(cx, |view, cx| view.show(behind, cx));
    redraw(cx);
}

#[gpui::test]
fn a_banner_peeks_under_the_bar_and_waits_while_the_pointer_is_on_it(cx: &mut TestAppContext) {
    let (services, feed) = with_feed(Vec::new());
    let (shell, view, cx) = open_surface(cx, services);
    assert!(!painted(cx, "banner-1"));
    arrive(cx, &feed, &view, message("hola", &[]));
    let column = stage(cx).banners();
    let banner = bounds(cx, "banner-1");
    assert_eq!(
        (f32::from(banner.left()), f32::from(banner.top())),
        (column.x, column.y - BAR_HEIGHT)
    );
    assert_eq!(
        (f32::from(banner.size.width), f32::from(banner.size.height)),
        (column.width, PLAIN)
    );

    cx.simulate_mouse_move(banner.center(), None, Modifiers::none());
    redraw(cx);
    cx.executor().advance_clock(Duration::from_secs(30));
    redraw(cx);
    assert!(painted(cx, "banner-1"), "con el puntero encima espera");

    cx.simulate_mouse_move(point(px(1.0), px(1.0)), None, Modifiers::none());
    redraw(cx);
    cx.executor().advance_clock(AFTER_HOVER + ARRIVE);
    redraw(cx);
    assert!(!painted(cx, "banner-1"));
    // Se recogió, pero sigue guardado.
    shell.read_with(cx, |shell, _| assert_eq!(shell.center().notices().len(), 1));
}

#[gpui::test]
fn a_banner_can_be_opened_or_just_removed(cx: &mut TestAppContext) {
    let (services, feed) = with_feed(Vec::new());
    let (_shell, view, cx) = open_surface(cx, services);
    arrive(cx, &feed, &view, message("abrir", &[DEFAULT_ACTION]));
    arrive(cx, &feed, &view, message("otro", &[]));
    let column = stage(cx).banners();
    // El más nuevo, arriba; el de antes, debajo.
    assert_eq!(top(cx, "banner-2"), column.y - BAR_HEIGHT);
    assert_eq!(
        top(cx, "banner-1"),
        top(cx, "banner-2") + PLAIN + NOTICE_GAP
    );

    click(cx, "banner-close-2");
    assert!(!painted(cx, "banner-2"));
    assert_eq!(top(cx, "banner-1"), column.y - BAR_HEIGHT);
    assert_eq!(feed.closures(), vec![(2, Reason::Dismissed)]);

    click(cx, "banner-1");
    assert_eq!(feed.invocations(), vec![(1, DEFAULT_ACTION.to_string())]);
    assert!(!painted(cx, "banner-1"));
}

/// Con el puntero encima no se va, tampoco cuando su aplicación manda una versión nueva.
#[gpui::test]
fn a_banner_updated_under_the_pointer_keeps_waiting(cx: &mut TestAppContext) {
    let (services, feed) = with_feed(Vec::new());
    let (shell, view, cx) = open_surface(cx, services);
    arrive(cx, &feed, &view, message("descargando", &[]));
    let banner = bounds(cx, "banner-1");
    cx.simulate_mouse_move(banner.center(), None, Modifiers::none());
    redraw(cx);
    cx.executor().advance_clock(Duration::from_secs(30));
    redraw(cx);
    assert!(painted(cx, "banner-1"), "con el puntero encima espera");

    // Su aplicación lo pone al día; el puntero no se mueve de encima.
    feed.replace(1, message("descargado", &[]));
    cx.executor().advance_clock(ARRIVE);
    redraw(cx);
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.center().banners()[0].message.summary, "descargado");
    });
    cx.executor().advance_clock(Duration::from_secs(30));
    redraw(cx);
    assert!(painted(cx, "banner-1"), "sigue bajo el puntero");
}
