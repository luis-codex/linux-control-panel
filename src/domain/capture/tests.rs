use super::*;

fn told(sections: &[Section]) -> Vec<(&'static str, Vec<&str>)> {
    sections
        .iter()
        .map(|section| {
            let ids = section.rows.iter().map(|row| row.id.as_str()).collect();
            (section.heading, ids)
        })
        .collect()
}

#[test]
fn every_button_is_found_again_by_its_name() {
    for choice in Choice::ALL {
        assert_eq!(Choice::of(choice.id()), Some(choice));
    }
    assert_eq!(Choice::of("otra-cosa"), None);
}

#[test]
fn a_window_is_offered_only_when_there_is_one_to_pick() {
    assert_eq!(
        told(&sections(true, Recorder::Missing)),
        [(
            "Capturar",
            vec!["shoot-screen", "shoot-region", "shoot-window"]
        )]
    );
    assert_eq!(
        told(&sections(false, Recorder::Missing)),
        [("Capturar", vec!["shoot-screen", "shoot-region"])]
    );
}

#[test]
fn while_recording_the_only_thing_to_do_about_it_is_stop() {
    let idle = sections(false, Recorder::Idle);
    assert_eq!(
        told(&idle)[1],
        ("Grabar", vec!["record-screen", "record-region"])
    );
    assert!(
        idle.iter()
            .flat_map(|section| &section.rows)
            .all(|row| !row.lit)
    );
    let recording = sections(false, Recorder::Recording);
    assert_eq!(told(&recording)[1], ("Grabando", vec!["record-stop"]));
    assert!(recording[1].rows[0].lit, "el de parar va encendido");
}

/// Lo elegido en cada ajuste, por su nombre.
fn chosen(settings: &[Setting]) -> Vec<(&'static str, Vec<String>)> {
    settings
        .iter()
        .map(|setting| {
            let on = match &setting.pick {
                Pick::OneOf(segments) => segments
                    .iter()
                    .filter(|segment| segment.chosen)
                    .map(|segment| segment.tweak.id())
                    .collect(),
                Pick::Switch { tweak, on } => on.then(|| tweak.id()).into_iter().collect(),
            };
            (setting.title, on)
        })
        .collect()
}

#[test]
fn the_settings_show_what_is_chosen() {
    assert_eq!(
        chosen(&settings(Recording::default())),
        [
            ("Calidad", vec!["quality-very-high".to_string()]),
            ("FPS", vec!["fps-60".to_string()]),
            ("Sonido del equipo", vec!["system-audio".to_string()]),
            ("Micrófono", vec![]),
        ]
    );
}

#[test]
fn each_tweak_changes_its_own_setting_and_nothing_else() {
    let before = Recording::default();
    let ultra = Tweak::Quality(Quality::Ultra).applied(before);
    assert_eq!(
        ultra,
        Recording {
            quality: Quality::Ultra,
            ..before
        }
    );
    let slow = Tweak::Fps(Fps::CHOICES[0]).applied(ultra);
    assert_eq!((slow.fps.get(), slow.quality), (30, Quality::Ultra));
    // Los de sí o no cambian a lo contrario, y de vuelta.
    let with_mic = Tweak::Microphone.applied(slow);
    assert!(with_mic.microphone && with_mic.system_audio);
    assert_eq!(Tweak::Microphone.applied(with_mic), slow);
    let silent = Tweak::SystemAudio.applied(slow);
    assert!(!silent.system_audio && !silent.microphone);
    assert_eq!(
        chosen(&settings(silent)),
        [
            ("Calidad", vec!["quality-ultra".to_string()]),
            ("FPS", vec!["fps-30".to_string()]),
            ("Sonido del equipo", vec![]),
            ("Micrófono", vec![]),
        ]
    );
}

/// Unos fotogramas que no están entre los del panel, escritos a mano, se ven y van elegidos.
#[test]
fn a_frame_rate_from_the_file_is_offered_too() {
    let custom = Recording {
        fps: Fps::from(75),
        ..Recording::default()
    };
    let Pick::OneOf(rates) = &settings(custom)[1].pick else {
        panic!("los fotogramas se eligen entre varios");
    };
    let labels: Vec<&str> = rates.iter().map(|rate| rate.label.as_str()).collect();
    assert_eq!(labels, ["30", "60", "75", "120"]);
    assert_eq!(chosen(&settings(custom))[1].1, ["fps-75"]);
}

#[test]
fn every_tweak_has_its_own_name() {
    let mut names: Vec<String> = settings(Recording::default())
        .iter()
        .flat_map(|setting| match &setting.pick {
            Pick::OneOf(segments) => segments.iter().map(|segment| segment.tweak.id()).collect(),
            Pick::Switch { tweak, .. } => vec![tweak.id()],
        })
        .collect();
    let all = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), all);
    // Ni se confunden con los de los botones de arriba.
    assert!(names.iter().all(|name| Choice::of(name).is_none()));
}
