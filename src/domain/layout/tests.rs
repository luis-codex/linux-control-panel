use super::*;

mod voice;

/// La pantalla del usuario, dos tamaños corrientes y el mínimo de la ventana de demostración.
const SIZES: [(f32, f32); 4] = [
    (1920.0, 1080.0),
    (1280.0, 800.0),
    (2560.0, 1440.0),
    (1100.0, 720.0),
];
/// Filas del buscador en la demostración.
const DEMO_ROWS: usize = 3;
/// El menú del sistema más largo: los dos temas, las dos barras, el monitor, reiniciar y apagar,
/// un aviso y el renglón de salir.
const MENU: [MenuLine; 18] = [
    MenuLine::Header,
    MenuLine::Separator,
    MenuLine::Heading,
    MenuLine::Choice,
    MenuLine::Choice,
    MenuLine::Separator,
    MenuLine::Heading,
    MenuLine::Choice,
    MenuLine::Choice,
    MenuLine::Separator,
    MenuLine::Choice,
    MenuLine::Separator,
    MenuLine::Choice,
    MenuLine::Choice,
    MenuLine::Separator,
    MenuLine::Heading,
    MenuLine::Notice,
    MenuLine::Choice,
];

#[test]
fn the_slots_fill_the_grid_without_overlapping() {
    let mut taken = [[false; COLUMNS as usize]; ROWS as usize];
    for slot in SLOTS {
        for row in slot.row..slot.row + slot.rows {
            for column in slot.column..slot.column + slot.columns {
                let cell = &mut taken[row as usize][column as usize];
                assert!(!*cell, "{:?} pisa la celda ({column}, {row})", slot.control);
                *cell = true;
            }
        }
    }
    assert!(
        taken.iter().flatten().all(|cell| *cell),
        "queda una celda vacía"
    );
}

#[test]
fn every_piece_fits_on_screen() {
    for (width, height) in SIZES {
        let layout = layout(width, height);
        let pieces = [
            layout.bar,
            layout.capsule,
            layout.panel,
            layout.spotlight(SPOTLIGHT_ROWS),
            layout.menu(&MENU),
        ];
        for (index, piece) in pieces.iter().enumerate() {
            assert!(
                layout.stage.contains(piece),
                "{width}x{height}: la pieza {index} se sale"
            );
        }
    }
}

/// La demostración enseña todo a la vez: ahí además nada se puede pisar.
#[test]
fn on_the_demo_stage_every_piece_fits_and_none_overlaps() {
    for (width, height) in SIZES {
        let layout = layout(width, height).staged();
        let pieces = [
            layout.bar,
            layout.panel,
            layout.spotlight(DEMO_ROWS),
            layout.menu(&MENU),
        ];
        for (index, piece) in pieces.iter().enumerate() {
            assert!(
                layout.stage.contains(piece),
                "{width}x{height}: la pieza {index} se sale"
            );
            for other in &pieces[index + 1..] {
                assert!(
                    !piece.intersects(other),
                    "{width}x{height}: dos piezas se pisan"
                );
            }
        }
    }
}

#[test]
fn the_controls_fill_the_panel_area() {
    let layout = layout(1920.0, 1080.0);
    for (slot, rect) in layout.controls {
        assert!(
            layout.panel.contains(&rect),
            "{:?} se sale del panel",
            slot.control
        );
        assert_eq!(layout.rect_of(slot.control), rect);
    }
    let ((_, first), (_, last)) = (layout.controls[0], layout.controls[SLOTS.len() - 1]);
    assert_eq!((first.x, first.y), (layout.panel.x, layout.panel.y));
    assert_eq!(
        (last.right(), last.bottom()),
        (layout.panel.right(), layout.panel.bottom())
    );
}

/// El cristal se pinta píxel a píxel: una pieza a medio píxel saldría borrosa.
#[test]
fn every_rect_lands_on_whole_pixels() {
    for (width, height) in SIZES {
        for layout in [layout(width, height), layout(width, height).staged()] {
            let controls = layout.controls.map(|(_, rect)| rect);
            let sheets = [
                layout.bar,
                layout.capsule,
                layout.haze,
                layout.panel,
                layout.spotlight(0),
                layout.spotlight(SPOTLIGHT_ROWS),
                layout.menu(&MENU),
            ];
            for rect in sheets.iter().chain(&controls) {
                for value in [rect.x, rect.y, rect.width, rect.height] {
                    assert_eq!(value, value.round(), "{width}x{height}: {rect:?}");
                }
            }
        }
    }
}

#[test]
fn the_bar_spans_the_top_and_the_panels_hang_below_it() {
    let layout = layout(1920.0, 1080.0);
    assert_eq!(
        layout.bar,
        Rect {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: BAR_HEIGHT
        }
    );
    let capsule = layout.capsule;
    assert!(layout.bar.contains(&capsule));
    assert_eq!(
        (capsule.x, layout.bar.right() - capsule.right()),
        (8.0, 8.0),
        "la cápsula deja el mismo aire a los dos lados"
    );
    assert_eq!(
        capsule.bottom(),
        BAR_HEIGHT,
        "y llega al borde de la franja"
    );
    let (haze, panel) = (layout.haze, layout.panel);
    assert_eq!(
        panel.right(),
        capsule.right() - 10.0,
        "los controles cuelgan cerca del final de la barra"
    );
    assert_eq!(panel.y, BAR_HEIGHT + 16.0);
    assert_eq!((panel.width, panel.height), (324.0, 408.0));
    let beyond = [
        panel.x - haze.x,
        panel.y - haze.y,
        haze.right() - panel.right(),
        haze.bottom() - panel.bottom(),
    ];
    assert_eq!(
        beyond, [56.0; 4],
        "el desenfoque sobresale lo mismo por los cuatro lados"
    );
    let menu = layout.menu(&MENU);
    assert_eq!(
        (menu.x, menu.y),
        (capsule.x, BAR_HEIGHT + 6.0),
        "el menú cuelga a ras del principio de la barra"
    );
    let search = layout.spotlight(0);
    assert_eq!(
        search.x + search.width / 2.0,
        960.0,
        "el buscador va centrado"
    );
}

#[test]
fn the_menu_is_as_tall_as_its_lines() {
    let layout = layout(1920.0, 1080.0);
    let empty = layout.menu(&[]);
    assert_eq!(empty.height, 2.0 * MENU_PAD, "sin renglones, solo el aire");
    let lines = [MenuLine::Header, MenuLine::Separator, MenuLine::Choice];
    let menu = layout.menu(&lines);
    assert_eq!(
        (menu.x, menu.y, menu.width),
        (empty.x, empty.y, empty.width)
    );
    assert_eq!(
        menu.height,
        2.0 * MENU_PAD
            + MenuLine::Header.height()
            + MenuLine::Separator.height()
            + MenuLine::Choice.height()
    );
}

/// En la demostración el buscador se encoge antes que pisar el menú o el panel.
#[test]
fn on_a_narrow_demo_stage_the_search_shrinks_to_fit_between_its_neighbours() {
    let wide = layout(1920.0, 1080.0).staged().spotlight(0);
    assert_eq!((wide.width, wide.x + wide.width / 2.0), (640.0, 960.0));
    let narrow = layout(1100.0, 720.0).staged();
    let search = narrow.spotlight(0);
    assert!(search.width < 640.0 && search.width >= CELL);
    assert!(search.x >= narrow.menu(&MENU).right() && search.right() <= narrow.panel.x);
}

#[test]
fn the_search_grows_downwards_with_its_results() {
    let layout = layout(1920.0, 1080.0);
    let empty = layout.spotlight(0);
    assert_eq!(
        empty.height, SPOTLIGHT_FIELD,
        "sin resultados, solo el campo"
    );
    let two = layout.spotlight(2);
    assert_eq!((two.x, two.y, two.width), (empty.x, empty.y, empty.width));
    assert_eq!(two.height, SPOTLIGHT_FIELD + 2.0 * SPOTLIGHT_ROW + 10.0);
    assert_eq!(
        layout.spotlight(40),
        layout.spotlight(SPOTLIGHT_ROWS),
        "no pasa de las filas que caben"
    );
}

#[test]
fn the_slider_knob_stays_under_the_pointer_and_inside_the_track() {
    let track = layout(1920.0, 1080.0).sound_track();
    for value in [0.0, 0.25, 0.5, 0.8, 1.0] {
        let knob_center = track.x + track.knob_offset(value) + KNOB.0 / 2.0;
        assert!(
            (track.value_at(knob_center) - value).abs() < 1e-4,
            "{value}"
        );
        assert!(track.knob_offset(value) + KNOB.0 <= track.width + 1e-3);
    }
    assert_eq!(track.value_at(track.x - 500.0), 0.0);
    assert_eq!(track.value_at(track.x + track.width + 500.0), 1.0);
}

#[test]
fn a_point_is_inside_a_rect_up_to_its_far_edges() {
    let rect = Rect {
        x: 10.0,
        y: 20.0,
        width: 30.0,
        height: 40.0,
    };
    assert!(rect.holds(10.0, 20.0) && rect.holds(39.9, 59.9));
    assert!(!rect.holds(40.0, 30.0) && !rect.holds(20.0, 60.0) && !rect.holds(9.9, 30.0));
}

#[test]
fn the_spaces_hang_centered_under_the_bar_and_keep_the_screen_proportion() {
    let layout = layout(1920.0, 1080.0);
    let spaces = layout.spaces(3);
    assert_eq!(spaces.thumbs.len(), 3);
    let middle = spaces.sheet.x + spaces.sheet.width / 2.0;
    assert!((middle - 960.0).abs() <= 1.0, "centrada: {middle}");
    assert!(spaces.sheet.y >= layout.bar.bottom());
    for thumb in &spaces.thumbs {
        assert!(spaces.sheet.contains(thumb));
        assert!((thumb.width / thumb.height - 1920.0 / 1080.0).abs() < 0.02);
    }
    assert!(
        spaces
            .thumbs
            .windows(2)
            .all(|pair| pair[0].right() < pair[1].x)
    );
}

#[test]
fn many_spaces_shrink_their_miniatures_and_never_leave_the_screen() {
    let layout = layout(1280.0, 800.0);
    let (few, many) = (layout.spaces(2), layout.spaces(12));
    assert_eq!(many.thumbs.len(), 12);
    assert!(many.thumbs[0].width < few.thumbs[0].width);
    assert!(layout.stage.contains(&many.sheet));
    // Los que no caben ni con la miniatura más estrecha se quedan fuera de la vista.
    let crowd = layout.spaces(60);
    assert!(crowd.thumbs.len() < 60 && layout.stage.contains(&crowd.sheet));
    // Sin espacios que enseñar deja sitio para uno: nunca devuelve una pieza vacía.
    assert_eq!(layout.spaces(0).thumbs.len(), 1);
}

/// En la demostración todas las piezas están a la vez: la vista de los espacios no pisa a las
/// demás.
#[test]
fn the_staged_spaces_fit_between_the_menu_the_panel_and_the_search() {
    for (width, height) in [(1100.0, 720.0), (1280.0, 800.0), (1920.0, 1080.0)] {
        let layout = layout(width, height).staged();
        let spaces = layout.spaces(3);
        let menu = layout.menu(&[MenuLine::Header]);
        assert!(spaces.sheet.x > menu.right(), "{width}: pisa el menú");
        assert!(
            spaces.sheet.right() < layout.panel.x,
            "{width}: pisa el panel"
        );
        assert!(
            spaces.sheet.bottom() < layout.spotlight(0).y,
            "{width}: pisa el buscador"
        );
    }
}

#[test]
fn a_window_lands_in_its_miniature_where_it_is_on_the_screen() {
    let stage = Rect {
        x: 0.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
    };
    let thumb = Rect {
        x: 100.0,
        y: 50.0,
        width: 192.0,
        height: 108.0,
    };
    let right_half = Rect {
        x: 960.0,
        y: 0.0,
        width: 960.0,
        height: 1080.0,
    };
    let seen = miniature(right_half, stage, thumb).expect("la ventana se ve");
    let placed = seen.place;
    assert!((placed.x - 196.0).abs() < 0.01, "empieza a media miniatura");
    // Casi entera: solo se queda fuera lo que tapa la esquina redonda, a la derecha.
    assert_eq!((seen.part.x, seen.part.y > 0.0), (0.0, true));
    assert!(
        seen.part.width > 0.97 && seen.part.height > 0.95,
        "{seen:?}"
    );
    // Con media ventana fuera de la pantalla, por la izquierda, lo que se ve es su mitad
    // derecha, y ocupa el sitio de esa mitad: ni más ancho ni la ventana entera.
    let half_out = Rect {
        x: -480.0,
        y: 270.0,
        width: 960.0,
        height: 540.0,
    };
    let seen = miniature(half_out, stage, thumb).expect("media ventana se ve");
    assert!((seen.part.x - 0.5).abs() < 0.03 && (seen.part.right() - 1.0).abs() < 0.001);
    assert_eq!((seen.part.y, seen.part.height), (0.0, 1.0), "{seen:?}");
    let shown = (seen.part.width * 960.0, seen.part.height * 540.0);
    let ratio = (seen.place.width / shown.0) / (seen.place.height / shown.1);
    assert!(
        (ratio - 1.0).abs() < 0.001,
        "se encoge igual a lo ancho que a lo alto"
    );
    assert_eq!(Visible::whole(placed).part.right(), 1.0);
    // No toca el borde: la esquina de la miniatura es redonda.
    assert!(placed.right() < thumb.right() && placed.y > thumb.y);
    assert!(thumb.contains(&placed));
    // Fuera de la pantalla, o tan pequeña que no se vería, no se pinta.
    let outside = Rect {
        x: 2000.0,
        ..right_half
    };
    assert_eq!(miniature(outside, stage, thumb), None);
    let speck = Rect {
        x: 10.0,
        y: 10.0,
        width: 4.0,
        height: 4.0,
    };
    assert_eq!(miniature(speck, stage, thumb), None);
}

#[test]
fn a_detail_takes_the_place_of_the_panel_and_grows_with_its_rows() {
    use DetailLine::{Fold, Header, Heading, Note, Row, Slider};
    for (width, height) in SIZES {
        let layout = layout(width, height);
        let empty = layout.detail(&[Header, Note]);
        assert_eq!(empty.sheet.height, 50.0 + 36.0 + DETAIL_PAD);
        assert_eq!(
            (empty.sheet.x, empty.sheet.y, empty.sheet.width),
            (layout.panel.x, layout.panel.y, layout.panel.width),
            "cuelga donde el panel"
        );
        assert_eq!(empty.pinned, 50.0);
        let sound = layout.detail(&[Header, Slider, Heading, Row, Row, Heading, Row]);
        assert_eq!(sound.pinned, 90.0, "el deslizador tampoco se desplaza");
        assert_eq!(
            sound.sheet.height,
            90.0 + 2.0 * 26.0 + 3.0 * 40.0 + DETAIL_PAD
        );
        let folded = layout.detail(&[Header, Heading, Row, Fold]);
        assert_eq!(folded.sheet.height, 50.0 + 26.0 + 40.0 + 36.0 + DETAIL_PAD);
        // Con más renglones de los que caben no crece sin fin ni se sale de la pantalla, y acaba
        // a media altura de un renglón: se ve que hay más.
        let mut many = vec![Header, Heading];
        many.extend([Row; 60]);
        let full = layout.detail(&many);
        assert!(full.sheet.bottom() <= height - 12.0, "{width}×{height}");
        assert!(layout.stage.contains(&full.sheet));
        assert!(full.sheet.height <= 460.0, "{width}×{height}");
        let into_the_rows = full.sheet.height - 50.0 - 26.0;
        assert_eq!(into_the_rows % 40.0, 20.0, "{width}×{height}");
        // Los que caben justos no se cortan.
        let mut fits = vec![Header, Heading];
        fits.extend([Row; 5]);
        assert_eq!(layout.detail(&fits).sheet.height, 76.0 + 200.0 + DETAIL_PAD);
    }
}

/// Se redondean los bordes, no el tamaño: dos ventanas que se tocan se siguen tocando.
#[test]
fn snapping_puts_every_edge_on_a_whole_pixel_and_keeps_neighbours_together() {
    let left = Rect {
        x: 10.3,
        y: 4.6,
        width: 20.4,
        height: 9.9,
    };
    let right = Rect {
        x: left.right(),
        ..left
    };
    for scale in [1.0_f32, 1.5, 2.0] {
        let (one, other) = (snapped(left, scale), snapped(right, scale));
        for edge in [one.x, one.y, one.right(), one.bottom(), other.right()] {
            let physical = edge * scale;
            assert!(
                (physical - physical.round()).abs() < 1e-3,
                "{edge} a escala {scale}"
            );
        }
        assert!(
            (one.right() - other.x).abs() < 1e-3,
            "a escala {scale} queda un hueco o se montan"
        );
    }
    // A escala 1: de 10,3 a 30,7 son 21 px, no los 20 de redondear el ancho.
    assert_eq!(snapped(left, 1.0).width, 21.0);
    // Lo que no llega a un px sigue midiendo uno.
    let speck = Rect {
        x: 3.1,
        y: 3.1,
        width: 0.2,
        height: 0.2,
    };
    assert_eq!(snapped(speck, 2.0).width, 0.5);
}

/// «No molestar» lleva nombre; debajo, el modo oscuro y la captura son botones redondos que
/// entre los dos ocupan su mismo ancho.
#[test]
fn the_small_controls_are_round_buttons_under_the_pill_of_their_column() {
    let layout = layout(1920.0, 1080.0);
    let of = |control: Control| {
        let found = layout
            .controls
            .into_iter()
            .find(|(slot, _)| slot.control == control);
        found.expect("está en la rejilla")
    };
    let (quiet, pill) = of(Control::Quiet);
    assert!(
        !quiet.is_round(),
        "al que lleva nombre no le basta una celda"
    );
    let ((dark, left), (capture, right)) = (of(Control::DarkMode), of(Control::Capture));
    for (slot, rect) in [(dark, left), (capture, right)] {
        assert!(slot.is_round(), "{:?}", slot.control);
        assert_eq!((rect.width, rect.height), (CELL, CELL));
        assert_eq!(slot.radius(), CELL / 2.0, "un círculo");
        assert_eq!(rect.y, pill.bottom() + GAP);
    }
    assert_eq!((left.x, right.right()), (pill.x, pill.right()));
    assert_eq!(right.x, left.right() + GAP);
}

/// El detalle de captura lleva filas de botones en vez de renglones.
#[test]
fn a_detail_of_buttons_is_as_tall_as_its_rows_of_them() {
    use DetailLine::{Header, Heading, Note, Tiles};
    let layout = layout(1920.0, 1080.0);
    let place = layout.detail(&[Header, Heading, Tiles, Heading, Tiles]);
    assert_eq!(place.sheet.height, 50.0 + 2.0 * (26.0 + 82.0) + DETAIL_PAD);
    assert_eq!(place.pinned, 50.0, "solo su nombre se queda quieto");
    let noted = layout.detail(&[Header, Heading, Tiles, Note]);
    assert_eq!(noted.sheet.height, 50.0 + 26.0 + 82.0 + 36.0 + DETAIL_PAD);
}

#[test]
fn the_monitor_hangs_centred_under_its_readouts_without_leaving_the_bar() {
    let layout = layout(1920.0, 1080.0);
    let lines = [
        MonitorLine::Title,
        MonitorLine::Chart { tall: true },
        MonitorLine::Axis,
        MonitorLine::Legend,
        MonitorLine::Cores,
        MonitorLine::Note,
        MonitorLine::Separator,
        MonitorLine::Title,
        MonitorLine::Chart { tall: false },
        MonitorLine::Axis,
        MonitorLine::Note,
        MonitorLine::Separator,
        MonitorLine::Title,
        MonitorLine::Name,
        MonitorLine::Meter,
        MonitorLine::Note,
    ];
    // Una gráfica ocupa lo que mide más la línea en la que se apoya; la del procesador, más.
    assert_eq!(
        MonitorLine::Chart { tall: true }.height(),
        CHART.0 + CHART_BASE
    );
    assert_eq!(
        MonitorLine::Chart { tall: false }.height(),
        MonitorLine::plot(false) + CHART_BASE
    );
    assert!(MonitorLine::plot(true) > MonitorLine::plot(false));
    let sheet = layout.monitor(Some(1540.0), &lines);
    assert_eq!(sheet.width, layout.panel.width);
    assert_eq!(
        sheet.x + sheet.width / 2.0,
        1540.0,
        "centrado bajo sus cifras"
    );
    assert_eq!(
        sheet.y,
        layout.menu(&[]).y,
        "cuelga a la altura de los menús"
    );
    let rows: f32 = lines.iter().map(|line| line.height()).sum();
    assert_eq!(sheet.height, 2.0 * MONITOR_PAD.0 + rows);
    // Pegado a un lado, no se sale de la cápsula de la barra.
    let right = layout.monitor(Some(1900.0), &lines);
    assert_eq!(right.right(), layout.capsule.right());
    let left = layout.monitor(Some(20.0), &lines);
    assert_eq!(left.x, layout.capsule.x);
    // Mientras no se sabe dónde quedaron las cifras, va en la columna del panel de control.
    assert_eq!(layout.monitor(None, &lines).x, layout.panel.x);
    assert_eq!(layout.monitor(None, &[]).height, 2.0 * MONITOR_PAD.0);
    // En un px entero aunque las cifras caigan a medias.
    assert_eq!(layout.monitor(Some(1000.4), &lines).x.fract(), 0.0);
}

#[test]
fn the_core_bars_fill_the_row_in_whole_pixels() {
    let width = layout(1920.0, 1080.0).panel.width - 2.0 * MONITOR_PAD.1;
    for count in [1_usize, 2, 4, 6, 8, 12, 16, 20, 24, 28, 32, 48, 64] {
        let columns = columns(count, width).expect("caben");
        let block = count as f32 * columns.bar + (count - 1) as f32 * columns.gap;
        assert!(columns.bar >= 2.0, "{count}: barras de {} px", columns.bar);
        assert_eq!(
            (
                columns.bar.fract(),
                columns.gap.fract(),
                columns.inset.fract()
            ),
            (0.0, 0.0, 0.0),
            "{count}"
        );
        assert!(
            columns.inset >= 0.0 && columns.inset + block <= width,
            "{count}: se salen"
        );
        assert!(
            width - block < count as f32 + 1.0,
            "{count}: sobra más de un px por barra"
        );
    }
    assert_eq!(columns(0, width), None);
    assert_eq!(columns(400, width), None, "no cabe ni un px de cada una");
}
