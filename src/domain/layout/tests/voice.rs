//! La fila de la voz: el dictado y la reunión, encima del sonido.

use super::*;

fn of(layout: &Layout, control: Control) -> (Slot, Rect) {
    let found = layout
        .controls
        .into_iter()
        .find(|(slot, _)| slot.control == control);
    found.expect("está en la rejilla")
}

#[test]
fn dictation_and_meeting_are_two_pills_in_a_row_of_their_own_above_the_sound() {
    for (width, height) in SIZES {
        let layout = layout(width, height);
        let ((dictation, left), (meeting, right)) = (
            of(&layout, Control::Dictation),
            of(&layout, Control::Meeting),
        );
        let (quiet, pill) = of(&layout, Control::Quiet);
        // Como la de «No molestar»: con nombre, del mismo tamaño y con la misma esquina.
        for (slot, rect) in [(dictation, left), (meeting, right)] {
            assert!(!slot.is_round(), "{:?}", slot.control);
            assert_eq!((rect.width, rect.height), (pill.width, pill.height));
            assert_eq!(slot.radius(), quiet.radius());
        }
        // Cada una en una columna de píldoras, la del Wi-Fi y la del Bluetooth.
        let ((_, wifi), (_, bluetooth)) =
            (of(&layout, Control::Wifi), of(&layout, Control::Bluetooth));
        assert_eq!((left.x, right.x), (wifi.x, bluetooth.x));
        assert_eq!((left.y, right.x), (right.y, left.right() + GAP));
        // Debajo de lo que había…
        let ((_, playing), (_, capture)) = (
            of(&layout, Control::NowPlaying),
            of(&layout, Control::Capture),
        );
        assert_eq!(left.y, playing.bottom() + GAP);
        assert_eq!(right.y, capture.bottom() + GAP);
        // …y encima del sonido, que baja una fila y sigue cerrando el panel.
        let (_, sound) = of(&layout, Control::Sound);
        assert_eq!(sound.y, left.bottom() + GAP);
        assert_eq!(sound.bottom(), layout.panel.bottom());
        assert_eq!((sound.x, sound.width), (layout.panel.x, layout.panel.width));
    }
}

#[test]
fn the_panel_is_five_rows_tall() {
    let layout = layout(1920.0, 1080.0);
    assert_eq!(ROWS, 5);
    assert_eq!(layout.panel.height, 5.0 * CELL + 4.0 * GAP);
    assert_eq!(layout.controls.len(), 9);
    // Con una fila más sigue cabiendo en la ventana más pequeña, con su fondo desenfocado.
    for (width, height) in SIZES {
        let layout = super::layout(width, height);
        assert!(layout.panel.bottom() <= height, "{width} × {height}");
        assert!(layout.haze.bottom() <= height, "{width} × {height}");
    }
}
