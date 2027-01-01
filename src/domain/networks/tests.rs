use super::*;

fn network(ssid: &str, signal: u8) -> Network {
    Network {
        ssid: ssid.to_string(),
        signal,
        secured: true,
        known: false,
        connected: false,
    }
}

#[test]
fn the_air_is_tidied_one_entry_per_name_best_first() {
    let seen = vec![
        network("Oficina", 40),
        network("", 90),
        Network {
            known: true,
            ..network("Casa", 55)
        },
        network("Oficina", 71),
        Network {
            connected: true,
            known: true,
            ..network("Casa", 30)
        },
        network("Vecinos", 71),
    ];
    let tidy = arrange(seen);
    let names: Vec<(&str, u8)> = tidy
        .iter()
        .map(|network| (network.ssid.as_str(), network.signal))
        .collect();
    // La conectada primero, con la mejor señal de sus puntos de acceso; a igual señal, por nombre.
    assert_eq!(names, [("Casa", 55), ("Oficina", 71), ("Vecinos", 71)]);
    assert!(tidy[0].connected && tidy[0].known);
}

#[test]
fn known_networks_and_the_rest_go_in_their_own_sections() {
    let networks = arrange(vec![
        Network {
            connected: true,
            known: true,
            ..network("Casa", 80)
        },
        Network {
            secured: false,
            ..network("Cafetería", 50)
        },
        network("Oficina", 60),
    ]);
    // Las que el sistema no conoce esperan plegadas a que se pidan.
    let folded = sections(&networks, None, false);
    assert_eq!(folded.len(), 2);
    assert_eq!((folded[0].fold, folded[1].fold), (None, Some(false)));
    assert_eq!((folded[0].rows.len(), folded[1].rows.len()), (1, 0));

    let sections = sections(&networks, Some("Cafetería"), true);
    let headings: Vec<&str> = sections.iter().map(|section| section.heading).collect();
    assert_eq!(headings, ["Redes conocidas", "Otras redes"]);
    assert_eq!(sections[1].fold, Some(true));
    let home = &sections[0].rows[0];
    assert!(home.lit && !home.locked);
    assert_eq!(home.glyph, Glyph::Wifi, "con buena señal, todas las rayas");
    assert_eq!(home.note.as_deref(), Some("Conectada"));
    let (office, cafe) = (&sections[1].rows[0], &sections[1].rows[1]);
    assert!(office.locked, "pide contraseña y el sistema no la sabe");
    assert_eq!((office.glyph, cafe.glyph), (Glyph::Wifi, Glyph::WifiFair));
    assert!(!cafe.locked && cafe.note.as_deref() == Some(WORKING));
}

#[test]
fn a_section_with_nothing_is_left_out() {
    let open = Network {
        secured: false,
        ..network("Invitados", 20)
    };
    assert!(open.joins_directly() && !network("Oficina", 9).joins_directly());
    // Sin ninguna conocida, las demás son lo único que hay: van a la vista y no se pliegan.
    let listed = sections(&[open], None, false);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].heading, "Otras redes");
    assert_eq!((listed[0].fold, listed[0].rows.len()), (None, 1));
    assert!(sections(&[], None, false).is_empty());
}
