use super::*;
use crate::domain::layout::layout;
use crate::domain::notifications::Action;

fn message(body: &str, actions: &[&str]) -> Message {
    Message {
        summary: "Título".to_string(),
        body: body.to_string(),
        actions: actions
            .iter()
            .map(|key| Action {
                key: key.to_string(),
                label: key.to_string(),
            })
            .collect(),
        ..Message::default()
    }
}

#[test]
fn a_card_is_as_tall_as_what_it_says() {
    let height = |body: &str, actions: &[&str]| NoticeShape::of(&message(body, actions)).height();
    // Sin cuerpo manda el icono; cada línea de cuerpo la hace crecer, hasta dos.
    assert_eq!(height("", &[]), 60.0);
    assert_eq!(height("Una línea", &[]), 72.0);
    assert_eq!(height(&"palabra ".repeat(30), &[]), 88.0);
    // Los botones añaden su renglón; pulsar el aviso entero no es un botón.
    assert_eq!(height("", &["reply"]), 94.0);
    assert_eq!(height("", &[DEFAULT_ACTION]), 60.0);
}

#[test]
fn banners_hang_under_the_bar_in_the_column_of_the_control_center() {
    let layout = layout(1920.0, 1080.0);
    let column = layout.banners();
    assert_eq!(
        (column.x, column.width),
        (layout.panel.x, layout.panel.width)
    );
    assert_eq!(column.y, BAR_HEIGHT + BANNER_DROP);
    assert_eq!(column.bottom(), layout.stage.bottom() - FLOOR);
}

#[test]
fn the_center_grows_with_its_list_until_the_screen_ends() {
    let layout = layout(1920.0, 1080.0);
    let short = layout.center(200.0);
    assert_eq!(
        short.head,
        Rect {
            height: CENTER_HEAD,
            ..layout.panel
        }
    );
    assert_eq!(short.list.y, short.head.bottom() + NOTICE_GAP);
    assert_eq!(short.list.height, 200.0);
    assert_eq!(
        (short.body.y, short.body.bottom()),
        (short.head.y, short.list.bottom())
    );
    // Una lista que no cabe se queda en lo que da la pantalla: el resto se desplaza dentro.
    let long = layout.center(5000.0);
    assert_eq!(long.list.bottom(), layout.stage.bottom() - FLOOR);
    assert_eq!(long.body.bottom(), long.list.bottom());
    assert_eq!(long.head, short.head);
}
