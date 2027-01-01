use super::*;

const LISTENING_NOW: Voice = Voice::Running {
    dictation: Dictation::Listening,
    meeting: Meeting::Idle,
};
const IN_A_MEETING: Voice = Voice::Running {
    dictation: Dictation::Idle,
    meeting: Meeting::Recording,
};
const WRITING_UP: Voice = Voice::Running {
    dictation: Dictation::Transcribing,
    meeting: Meeting::Transcribing,
};
/// En marcha, con las reuniones sin activar.
const NO_MEETINGS: Voice = Voice::Running {
    dictation: Dictation::Idle,
    meeting: Meeting::Unavailable,
};

fn face(text: &'static str, lit: bool) -> Face {
    Face { text, lit }
}

#[test]
fn each_control_says_how_it_goes_and_lights_while_hex_is_at_it() {
    for kind in Kind::ALL {
        assert_eq!(Voice::IDLE.face(kind), face("Listo", false), "{kind:?}");
        // Sin Hex, apagado o sin contestar, los dos dicen lo mismo y ninguno se enciende.
        for gone in [Voice::Missing, Voice::Stopped, Voice::Failed] {
            assert_eq!(gone.face(kind), face("No disponible", false), "{gone:?}");
        }
        assert_eq!(WRITING_UP.face(kind), face("Transcribiendo", true));
    }
    assert_eq!(
        LISTENING_NOW.face(Kind::Dictation),
        face("Escuchando…", true)
    );
    assert_eq!(LISTENING_NOW.face(Kind::Meeting), face("Listo", false));
    assert_eq!(IN_A_MEETING.face(Kind::Meeting), face("Grabando", true));
    assert_eq!(IN_A_MEETING.face(Kind::Dictation), face("Listo", false));
    // Con las reuniones sin activar, solo su control lo dice.
    assert_eq!(
        NO_MEETINGS.face(Kind::Meeting),
        face("No disponible", false)
    );
    assert_eq!(NO_MEETINGS.face(Kind::Dictation), face("Listo", false));
    assert_eq!(Voice::default(), Voice::Missing, "hasta que conteste");
}

#[test]
fn a_click_asks_for_what_fits_how_hex_is() {
    // Un clic empieza y otro para.
    assert_eq!(
        Voice::IDLE.request(Kind::Dictation),
        Some(Request::ToggleDictation)
    );
    assert_eq!(
        LISTENING_NOW.request(Kind::Dictation),
        Some(Request::ToggleDictation)
    );
    assert_eq!(
        Voice::IDLE.request(Kind::Meeting),
        Some(Request::RecordMeeting)
    );
    assert_eq!(
        IN_A_MEETING.request(Kind::Meeting),
        Some(Request::StopMeeting)
    );
    // Cada control va por su lado: en una reunión se puede dictar.
    assert_eq!(
        IN_A_MEETING.request(Kind::Dictation),
        Some(Request::ToggleDictation)
    );
    for kind in Kind::ALL {
        // Apagado, cualquiera de los dos lo arranca; y nada más: no empieza a escuchar solo.
        assert_eq!(Voice::Stopped.request(kind), Some(Request::Start));
        // Sin instalar o sin contestar no hay a quién pedirle nada.
        assert_eq!(Voice::Missing.request(kind), None);
        assert_eq!(Voice::Failed.request(kind), None);
        // Lo que ya se pasa a texto acaba solo.
        assert_eq!(WRITING_UP.request(kind), None);
    }
    assert_eq!(NO_MEETINGS.request(Kind::Meeting), None);
    assert_eq!(
        NO_MEETINGS.request(Kind::Dictation),
        Some(Request::ToggleDictation)
    );
}

#[test]
fn what_was_asked_shows_before_hex_answers() {
    assert_eq!(
        Voice::IDLE.expecting(Request::ToggleDictation),
        LISTENING_NOW
    );
    assert_eq!(
        LISTENING_NOW.expecting(Request::ToggleDictation),
        Voice::Running {
            dictation: Dictation::Transcribing,
            meeting: Meeting::Idle,
        }
    );
    assert_eq!(Voice::IDLE.expecting(Request::RecordMeeting), IN_A_MEETING);
    assert_eq!(
        IN_A_MEETING.expecting(Request::StopMeeting),
        Voice::Running {
            dictation: Dictation::Idle,
            meeting: Meeting::Transcribing,
        }
    );
    // Arrancarlo no cambia nada hasta que conteste, y a lo que no encaja no se le hace caso.
    assert_eq!(Voice::Stopped.expecting(Request::Start), Voice::Stopped);
    assert_eq!(Voice::IDLE.expecting(Request::Start), Voice::IDLE);
    assert_eq!(Voice::IDLE.expecting(Request::StopMeeting), Voice::IDLE);
    assert_eq!(IN_A_MEETING.expecting(Request::RecordMeeting), IN_A_MEETING);
    assert_eq!(WRITING_UP.expecting(Request::ToggleDictation), WRITING_UP);
    assert_eq!(
        Voice::Missing.expecting(Request::ToggleDictation),
        Voice::Missing
    );
}

#[test]
fn the_bar_tells_only_what_a_click_there_can_stop() {
    assert!(LISTENING_NOW.is_dictating());
    // También en mitad de una reunión.
    let both = IN_A_MEETING.expecting(Request::ToggleDictation);
    assert!(both.is_dictating());
    // La reunión no es cosa de la barra, ni lo que ya se pasa a texto, que acaba solo.
    for quiet in [
        Voice::IDLE,
        IN_A_MEETING,
        WRITING_UP,
        Voice::Missing,
        Voice::Stopped,
        Voice::Failed,
    ] {
        assert!(!quiet.is_dictating(), "{quiet:?}");
    }
}

#[test]
fn each_control_of_the_panel_is_one_kind_and_scripts_get_plain_names() {
    for kind in Kind::ALL {
        assert_eq!(Kind::of(kind.control()), Some(kind));
    }
    assert_eq!(Kind::of(Control::Sound), None);
    assert_eq!(
        (Kind::Dictation.name(), Kind::Meeting.name()),
        ("Dictado", "Reunión")
    );
    assert_eq!(
        [Voice::Missing, Voice::Stopped, Voice::Failed, Voice::IDLE].map(Voice::slug),
        ["missing", "stopped", "failed", "running"]
    );
    assert_eq!(
        (
            IN_A_MEETING.meeting().slug(),
            LISTENING_NOW.dictation().slug()
        ),
        ("recording", "listening")
    );
    assert_eq!(
        (
            WRITING_UP.meeting().slug(),
            WRITING_UP.dictation().slug(),
            Voice::IDLE.meeting().slug(),
            Voice::IDLE.dictation().slug()
        ),
        ("transcribing", "transcribing", "idle", "idle")
    );
    assert_eq!(
        (
            Voice::Missing.meeting().slug(),
            Voice::Missing.dictation().slug()
        ),
        ("unavailable", "unavailable")
    );
    assert_eq!(
        EVERY,
        Duration::from_secs(2),
        "no se le pregunta más a menudo"
    );
}

/// Lo que dice un control tiene que caber entero bajo su nombre. Cuánto cabe se mira en las
/// capturas (`voz.png`); esto solo salta si alguien alarga un texto.
#[test]
fn what_a_control_says_is_short_enough_to_fit_under_its_name() {
    let said = [
        READY,
        LISTENING,
        RECORDING,
        TRANSCRIBING,
        UNAVAILABLE,
        STARTING,
        REFUSED,
    ];
    for text in said {
        assert!(text.chars().count() <= 14, "«{text}» no cabe");
    }
}
