use super::*;

const LOGO: Source = "logo";
const WIFI: Source = "wifi";
const SWITCHES: Source = "switches";

/// Un panel abierto con el puntero posado en su elemento.
fn hovered(source: Source, panel: Panel) -> Hang {
    let mut hang = Hang::default();
    assert_eq!(hang.aim(source, panel), Wait::Dwell);
    assert!(hang.elapsed(Wait::Dwell));
    assert_eq!((hang.open(), hang.hold()), (Some(panel), Some(Hold::Hover)));
    hang
}

#[test]
fn resting_the_pointer_opens_the_panel_and_passing_by_does_not() {
    hovered(LOGO, Panel::SystemMenu);
    let mut passing = Hang::default();
    assert_eq!(passing.aim(LOGO, Panel::SystemMenu), Wait::Dwell);
    assert_eq!(passing.leave(LOGO), Wait::Cancel, "se fue antes de tiempo");
    assert!(
        !passing.elapsed(Wait::Dwell),
        "aunque la espera llegue tarde"
    );
    assert_eq!(passing.open(), None);
}

#[test]
fn it_closes_a_moment_after_the_pointer_leaves_unless_it_reaches_the_panel() {
    let mut hang = hovered(LOGO, Panel::SystemMenu);
    assert_eq!(hang.leave(LOGO), Wait::Grace);
    assert_eq!(hang.inside(true), Wait::Cancel, "llegó al panel a tiempo");
    assert!(!hang.elapsed(Wait::Grace));
    assert_eq!(hang.open(), Some(Panel::SystemMenu));
    assert_eq!(hang.inside(false), Wait::Grace);
    assert!(hang.elapsed(Wait::Grace));
    assert_eq!(hang.open(), None);
}

#[test]
fn going_back_to_the_bar_element_keeps_it_open() {
    let mut hang = hovered(LOGO, Panel::SystemMenu);
    hang.leave(LOGO);
    hang.inside(true);
    assert_eq!(hang.aim(LOGO, Panel::SystemMenu), Wait::Cancel);
    assert_eq!(hang.inside(false), Wait::Cancel, "sigue sobre su elemento");
    assert!(!hang.elapsed(Wait::Grace));
    assert_eq!(hang.open(), Some(Panel::SystemMenu));
}

#[test]
fn a_click_pins_what_the_pointer_opened_and_the_next_click_closes_it() {
    let mut hang = hovered(SWITCHES, Panel::ControlCenter);
    assert_eq!(hang.press(Panel::ControlCenter), Wait::Cancel);
    assert_eq!(hang.hold(), Some(Hold::Pinned));
    assert_eq!(
        hang.leave(SWITCHES),
        Wait::Cancel,
        "fijo: no se cierra al irse"
    );
    assert!(!hang.elapsed(Wait::Grace));
    assert_eq!(hang.open(), Some(Panel::ControlCenter));
    hang.press(Panel::ControlCenter);
    assert_eq!(hang.open(), None);
}

#[test]
fn a_click_opens_it_pinned_without_waiting() {
    let mut hang = Hang::default();
    hang.aim(SWITCHES, Panel::ControlCenter);
    assert_eq!(hang.press(Panel::ControlCenter), Wait::Cancel);
    assert_eq!(
        (hang.open(), hang.hold()),
        (Some(Panel::ControlCenter), Some(Hold::Pinned))
    );
    assert!(
        !hang.elapsed(Wait::Dwell),
        "la espera que quedara no hace nada"
    );
    assert_eq!(hang.hold(), Some(Hold::Pinned));
}

/// Tras cerrarlo con un clic el puntero sigue encima: no se puede volver a abrir solo.
#[test]
fn after_closing_it_with_a_click_it_stays_closed_until_the_pointer_leaves() {
    let mut hang = hovered(LOGO, Panel::SystemMenu);
    hang.press(Panel::SystemMenu);
    hang.press(Panel::SystemMenu);
    assert_eq!(hang.open(), None);
    // GPUI repite la entrada al soltar el botón.
    assert_eq!(hang.aim(LOGO, Panel::SystemMenu), Wait::Cancel);
    assert!(!hang.elapsed(Wait::Dwell));
    assert_eq!(hang.open(), None);
    hang.leave(LOGO);
    assert_eq!(
        hang.aim(LOGO, Panel::SystemMenu),
        Wait::Dwell,
        "al volver, sí"
    );
}

#[test]
fn moving_to_another_element_switches_panel_at_once_and_keeps_the_hold() {
    let mut hang = hovered(LOGO, Panel::SystemMenu);
    assert_eq!(hang.aim(SWITCHES, Panel::ControlCenter), Wait::Cancel);
    assert_eq!(
        (hang.open(), hang.hold()),
        (Some(Panel::ControlCenter), Some(Hold::Hover))
    );
    // La salida del primero llega después de la entrada en el segundo.
    assert_eq!(hang.leave(LOGO), Wait::Keep);
    assert_eq!(hang.open(), Some(Panel::ControlCenter));
    hang.press(Panel::ControlCenter);
    hang.aim(LOGO, Panel::SystemMenu);
    assert_eq!(
        (hang.open(), hang.hold()),
        (Some(Panel::SystemMenu), Some(Hold::Pinned))
    );
}

/// Varios iconos abren el panel de control: pasar de uno a otro no lo cierra.
#[test]
fn two_elements_of_the_same_panel_hand_over_without_closing_it() {
    let mut hang = hovered(WIFI, Panel::ControlCenter);
    assert_eq!(hang.aim(SWITCHES, Panel::ControlCenter), Wait::Cancel);
    assert_eq!(hang.leave(WIFI), Wait::Keep);
    assert!(!hang.elapsed(Wait::Grace));
    assert_eq!(hang.open(), Some(Panel::ControlCenter));
    assert_eq!(hang.leave(SWITCHES), Wait::Grace);
}

#[test]
fn the_search_never_opens_by_hovering() {
    let mut hang = Hang::default();
    assert_eq!(hang.aim("search", Panel::Spotlight), Wait::Keep);
    assert!(!hang.elapsed(Wait::Dwell));
    assert_eq!(hang.open(), None);
    hang.press(Panel::Spotlight);
    assert_eq!(
        (hang.open(), hang.hold()),
        (Some(Panel::Spotlight), Some(Hold::Pinned))
    );
}

#[test]
fn an_order_from_outside_opens_it_pinned_and_closes_whatever_was_open() {
    let mut hang = Hang::default();
    hang.toggle(Panel::Spotlight);
    assert_eq!(hang.open(), Some(Panel::Spotlight));
    hang.toggle(Panel::ControlCenter);
    assert_eq!(
        (hang.open(), hang.hold()),
        (Some(Panel::ControlCenter), Some(Hold::Pinned))
    );
    hang.toggle(Panel::ControlCenter);
    assert_eq!(hang.open(), None);
    let mut by_pointer = hovered(LOGO, Panel::SystemMenu);
    by_pointer.toggle(Panel::SystemMenu);
    assert_eq!(
        by_pointer.open(),
        None,
        "la orden cierra el que abrió el puntero"
    );
}

#[test]
fn closing_forgets_where_the_pointer_was_inside() {
    let mut hang = hovered(LOGO, Panel::SystemMenu);
    hang.leave(LOGO);
    hang.inside(true);
    assert_eq!(hang.close(), Wait::Cancel);
    assert_eq!(hang.open(), None);
    assert_eq!(
        hang.inside(false),
        Wait::Keep,
        "cerrado no hay dentro ni fuera"
    );
    assert_eq!(hang.aim(LOGO, Panel::SystemMenu), Wait::Dwell);
    assert!(hang.elapsed(Wait::Dwell));
    assert_eq!(
        hang.leave(LOGO),
        Wait::Grace,
        "no cree que el puntero sigue dentro"
    );
}

/// El buscador tiene el teclado: rozar la barra mientras se escribe no lo cierra.
#[test]
fn hovering_the_bar_does_not_take_over_from_the_search() {
    let mut hang = Hang::default();
    hang.press(Panel::Spotlight);
    assert_eq!(hang.aim(LOGO, Panel::SystemMenu), Wait::Keep);
    assert!(!hang.elapsed(Wait::Dwell));
    assert_eq!(hang.open(), Some(Panel::Spotlight));
    hang.press(Panel::SystemMenu);
    assert_eq!(hang.open(), Some(Panel::SystemMenu), "con un clic, sí");
}

/// Elegir un espacio cierra su vista, y con el puntero aún en el indicador no se reabre sola.
#[test]
fn dismissing_a_panel_keeps_it_shut_while_the_pointer_stays_on_its_item() {
    let mut hang = Hang::default();
    assert_eq!(hang.aim("spaces", Panel::Workspaces), Wait::Dwell);
    assert!(hang.elapsed(Wait::Dwell));
    assert_eq!(hang.dismiss(Panel::Workspaces), Wait::Cancel);
    assert_eq!(hang.open(), None);
    assert!(
        !hang.elapsed(Wait::Dwell),
        "una espera que quedara no lo abre"
    );
    assert_eq!(hang.aim("spaces", Panel::Workspaces), Wait::Cancel);
    // Al irse y volver, sí.
    hang.leave("spaces");
    assert_eq!(hang.aim("spaces", Panel::Workspaces), Wait::Dwell);
}

/// Lo que se hace dentro del panel, lejos de su elemento de la barra, no lo deja dormido: al
/// posarse luego en el elemento se abre como siempre.
#[test]
fn dismissing_away_from_its_item_does_not_keep_a_panel_from_opening_later() {
    let mut hang = Hang::default();
    hang.aim("clock", Panel::Notifications);
    assert!(hang.elapsed(Wait::Dwell));
    hang.inside(true);
    hang.leave("clock");
    assert_eq!(hang.dismiss(Panel::Notifications), Wait::Cancel);
    assert_eq!(hang.open(), None);
    assert_eq!(hang.aim("clock", Panel::Notifications), Wait::Dwell);
    assert!(hang.elapsed(Wait::Dwell));

    // Tampoco lo que se descarta sin haberse abierto, como al atender un aviso bajo la barra.
    let mut hang = Hang::default();
    hang.dismiss(Panel::Notifications);
    assert_eq!(hang.aim("clock", Panel::Notifications), Wait::Dwell);
    assert!(hang.elapsed(Wait::Dwell));
}

/// El clic en un espacio puede llegar antes de que su vista se abra: entonces ya no se abre.
#[test]
fn dismissing_before_it_opens_cancels_the_opening() {
    let mut hang = Hang::default();
    assert_eq!(hang.aim("spaces", Panel::Workspaces), Wait::Dwell);
    assert_eq!(hang.dismiss(Panel::Workspaces), Wait::Cancel);
    assert!(!hang.elapsed(Wait::Dwell));
    assert_eq!(hang.open(), None);
}
