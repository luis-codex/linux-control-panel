use super::*;

fn device(name: &str, kind: AudioKind, selected: bool) -> AudioDevice {
    AudioDevice {
        name: name.to_string(),
        label: name.to_uppercase(),
        kind,
        selected,
    }
}

fn routes() -> Routes {
    Routes {
        outputs: vec![
            device("altavoces", AudioKind::Speaker, true),
            device("cascos", AudioKind::Headphones, false),
        ],
        inputs: vec![device("cascos", AudioKind::Microphone, true)],
    }
}

#[test]
fn the_kind_comes_from_the_port_in_use_or_from_the_direction() {
    let kind = AudioKind::from_port;
    assert_eq!(
        kind(Some("Headphones"), Flow::Output),
        AudioKind::Headphones
    );
    assert_eq!(kind(Some("HDMI"), Flow::Output), AudioKind::Display);
    assert_eq!(kind(Some("Analog"), Flow::Output), AudioKind::Speaker);
    assert_eq!(kind(Some("Analog"), Flow::Input), AudioKind::Microphone);
    assert_eq!(kind(None, Flow::Input), AudioKind::Microphone);
}

#[test]
fn outputs_and_inputs_are_rows_that_say_which_way_they_go() {
    let listed = sections(&routes());
    let headings: Vec<&str> = listed.iter().map(|section| section.heading).collect();
    assert_eq!(headings, ["Salida", "Entrada"]);
    let (output, input) = (&listed[0].rows[1], &listed[1].rows[0]);
    // Se llaman igual, pero cada renglón sabe de qué lado es.
    assert_eq!(Flow::of_row(&output.id), Some((Flow::Output, "cascos")));
    assert_eq!(Flow::of_row(&input.id), Some((Flow::Input, "cascos")));
    assert_eq!(Flow::of_row("cascos"), None);
    assert!(listed[0].rows[0].lit && !output.lit && input.lit);
    assert_eq!(output.title, "CASCOS");
}

#[test]
fn choosing_a_device_marks_it_and_only_on_its_side() {
    let chosen = routes().selecting(Flow::Output, "cascos");
    assert!(!chosen.outputs[0].selected && chosen.outputs[1].selected);
    assert!(chosen.inputs[0].selected, "la entrada no cambia");
    // Uno que no existe no deja la lista sin ninguno elegido.
    assert_eq!(routes().selecting(Flow::Output, "nada"), routes());
}

#[test]
fn the_output_in_use_is_the_selected_one() {
    assert_eq!(
        routes().output().map(|device| device.name.as_str()),
        Some("altavoces")
    );
    assert_eq!(Routes::default().output(), None, "sin leer no se sabe");
}
