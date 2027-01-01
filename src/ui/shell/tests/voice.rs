//! La voz: qué se le pide a Hex al pulsar sus controles y qué dicen ellos según esté.

use super::*;
use crate::domain::voice::{Dictation, EVERY, Kind, Meeting, Request, Voice};

const LISTENING: Voice = Voice::Running {
    dictation: Dictation::Listening,
    meeting: Meeting::Idle,
};
const READY: [(&str, bool); 2] = [("Listo", false); 2];
const UNAVAILABLE: [(&str, bool); 2] = [("No disponible", false); 2];

/// Pasa el tiempo que hay entre dos preguntas a Hex.
fn tick(cx: &mut TestAppContext) {
    cx.executor().advance_clock(EVERY);
    cx.run_until_parked();
}

/// Un escritorio cuyo Hex empieza como diga `voice`.
fn with(cx: &mut TestAppContext, voice: Voice) -> (Rig, Entity<Shell>) {
    let mut rig = Rig::new();
    rig.voice = Arc::new(MemoryVoice::new(voice));
    let shell = start(cx, rig.services(), Mode::Desktop);
    (rig, shell)
}

fn flip(cx: &mut TestAppContext, shell: &Entity<Shell>, control: Control) {
    shell.update(cx, |shell, cx| shell.flip(control, cx));
}

/// Lo que dicen los dos controles, el del dictado y el de la reunión, y si van encendidos.
fn faces(cx: &mut TestAppContext, shell: &Entity<Shell>) -> [(&'static str, bool); 2] {
    shell.read_with(cx, |shell, _| {
        Kind::ALL.map(|kind| {
            let face = shell.voice_face(kind);
            (face.text, face.lit)
        })
    })
}

/// Si pulsar cada uno le pediría algo a Hex.
fn live(cx: &mut TestAppContext, shell: &Entity<Shell>) -> [bool; 2] {
    shell.read_with(cx, |shell, _| {
        Kind::ALL.map(|kind| shell.voice_is_live(kind))
    })
}

fn voice(cx: &mut TestAppContext, shell: &Entity<Shell>) -> Voice {
    shell.read_with(cx, |shell, _| shell.voice())
}

fn troubled(cx: &mut TestAppContext, shell: &Entity<Shell>) -> [bool; 2] {
    shell.read_with(cx, |shell, _| {
        Kind::ALL.map(|kind| shell.is_troubled(kind.control()))
    })
}

#[gpui::test]
fn hex_is_asked_how_it_is_in_the_background_and_no_more_often_than_it_should(
    cx: &mut TestAppContext,
) {
    let rig = Rig::new();
    let services = rig.services();
    // Arrancar no espera por Hex: hasta que conteste se le da por no instalado.
    let (state, problems) = State::read(&services);
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(state.voice, Voice::Missing);
    assert_eq!(rig.voice.reads(), 0);
    let shell = cx.new(|cx| Shell::new(services, state, Mode::Desktop, cx));
    assert_eq!(faces(cx, &shell), UNAVAILABLE);
    cx.run_until_parked();
    assert_eq!(rig.voice.reads(), 1);
    assert_eq!(faces(cx, &shell), READY);
    assert_eq!(live(cx, &shell), [true, true]);

    // Se empieza a dictar con el atajo de Hex: la barra se entera a la siguiente pregunta.
    rig.voice.set(LISTENING);
    cx.executor()
        .advance_clock(EVERY - Duration::from_millis(100));
    cx.run_until_parked();
    assert_eq!(rig.voice.reads(), 1, "no se le pregunta más a menudo");
    assert!(!shell.read_with(cx, |shell, _| shell.is_dictating()));
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    assert_eq!(rig.voice.reads(), 2);
    assert!(shell.read_with(cx, |shell, _| shell.is_dictating()));
    assert_eq!(faces(cx, &shell), [("Escuchando…", true), ("Listo", false)]);
    tick(cx);
    assert_eq!(rig.voice.reads(), 3);
    assert!(rig.voice.asked().is_empty(), "preguntar no le pide nada");
}

#[gpui::test]
fn pressing_dictation_starts_it_and_pressing_again_stops_it(cx: &mut TestAppContext) {
    let (rig, shell) = with(cx, Voice::IDLE);
    let reads = rig.voice.reads();

    flip(cx, &shell, Control::Dictation);
    // Lo pedido se enseña sin esperar a Hex, y hasta que conteste no se le pide nada más.
    assert_eq!(faces(cx, &shell), [("Escuchando…", true), ("Listo", false)]);
    assert_eq!(live(cx, &shell), [false, false]);
    flip(cx, &shell, Control::Dictation);
    flip(cx, &shell, Control::Meeting);
    cx.run_until_parked();
    assert_eq!(
        rig.voice.asked(),
        [Request::ToggleDictation],
        "un clic, una orden"
    );
    assert_eq!(
        rig.voice.reads(),
        reads + 1,
        "y nada más pedirlo se le pregunta cómo quedó"
    );
    assert_eq!(voice(cx, &shell), LISTENING);
    assert_eq!(live(cx, &shell), [true, true]);

    flip(cx, &shell, Control::Dictation);
    assert_eq!(
        faces(cx, &shell)[0],
        ("Transcribiendo", true),
        "deja de escuchar y pasa a texto lo dicho"
    );
    assert!(!shell.read_with(cx, |shell, _| shell.is_dictating()));
    cx.run_until_parked();
    assert_eq!(rig.voice.asked(), [Request::ToggleDictation; 2]);
    assert_eq!(rig.voice.reads(), reads + 2);
    assert_eq!(faces(cx, &shell), READY);
    assert_eq!(troubled(cx, &shell), [false, false]);
}

#[gpui::test]
fn pressing_meeting_records_it_and_pressing_again_stops_and_transcribes(cx: &mut TestAppContext) {
    let (rig, shell) = with(cx, Voice::IDLE);

    flip(cx, &shell, Control::Meeting);
    assert_eq!(faces(cx, &shell), [("Listo", false), ("Grabando", true)]);
    cx.run_until_parked();
    assert_eq!(rig.voice.asked(), [Request::RecordMeeting]);
    assert_eq!(faces(cx, &shell), [("Listo", false), ("Grabando", true)]);
    assert!(
        !shell.read_with(cx, |shell, _| shell.is_dictating()),
        "de la reunión la barra no dice nada"
    );
    // En una reunión se puede dictar: cada control va por su lado.
    flip(cx, &shell, Control::Dictation);
    cx.run_until_parked();
    assert_eq!(
        faces(cx, &shell),
        [("Escuchando…", true), ("Grabando", true)]
    );
    flip(cx, &shell, Control::Dictation);
    cx.run_until_parked();

    flip(cx, &shell, Control::Meeting);
    assert_eq!(faces(cx, &shell)[1], ("Transcribiendo", true));
    cx.run_until_parked();
    assert_eq!(
        rig.voice.asked(),
        [
            Request::RecordMeeting,
            Request::ToggleDictation,
            Request::ToggleDictation,
            Request::StopMeeting
        ]
    );
    assert_eq!(faces(cx, &shell), READY);
    assert_eq!(troubled(cx, &shell), [false, false]);
}

#[gpui::test]
fn without_hex_installed_its_controls_say_so_and_ask_for_nothing(cx: &mut TestAppContext) {
    let (rig, shell) = with(cx, Voice::Missing);
    assert_eq!(faces(cx, &shell), UNAVAILABLE);
    assert_eq!(live(cx, &shell), [false, false]);
    flip(cx, &shell, Control::Dictation);
    flip(cx, &shell, Control::Meeting);
    cx.run_until_parked();
    assert!(rig.voice.asked().is_empty());
    assert_eq!(troubled(cx, &shell), [false, false]);
    assert!(!shell.read_with(cx, |shell, _| shell.is_dictating()));

    // El resto del panel sigue igual.
    flip(cx, &shell, Control::Wifi);
    cx.run_until_parked();
    assert_eq!(rig.wifi.read(), Ok(Radio::Off));

    // Si se instala y se arranca después, sus controles se enteran solos.
    rig.voice.set(Voice::IDLE);
    tick(cx);
    assert_eq!(faces(cx, &shell), READY);
}

#[gpui::test]
fn with_hex_stopped_a_press_starts_it_and_nothing_else(cx: &mut TestAppContext) {
    let (rig, shell) = with(cx, Voice::Stopped);
    assert_eq!(faces(cx, &shell), UNAVAILABLE);
    assert_eq!(live(cx, &shell), [true, true], "se le puede arrancar");

    flip(cx, &shell, Control::Meeting);
    assert_eq!(faces(cx, &shell), [("Abriendo…", false); 2]);
    assert_eq!(live(cx, &shell), [false, false]);
    cx.run_until_parked();
    assert_eq!(rig.voice.asked(), [Request::Start]);
    assert_eq!(
        voice(cx, &shell),
        Voice::IDLE,
        "arrancado, y sin grabar nada"
    );
    assert_eq!(faces(cx, &shell), READY);

    // El siguiente clic ya graba.
    flip(cx, &shell, Control::Meeting);
    cx.run_until_parked();
    assert_eq!(rig.voice.asked(), [Request::Start, Request::RecordMeeting]);
    assert_eq!(faces(cx, &shell)[1], ("Grabando", true));
}

#[gpui::test]
fn what_hex_refuses_is_told_on_its_control_and_the_rest_goes_on(cx: &mut TestAppContext) {
    let (rig, shell) = with(cx, Voice::IDLE);
    rig.voice.refuse(true);

    flip(cx, &shell, Control::Meeting);
    assert_eq!(faces(cx, &shell)[1], ("Grabando", true));
    cx.run_until_parked();
    assert_eq!(rig.voice.asked(), [Request::RecordMeeting]);
    assert_eq!(troubled(cx, &shell), [false, true], "lo dice su control");
    assert_eq!(
        faces(cx, &shell),
        [("Listo", false), ("No se pudo", false)],
        "con palabras, y apagado: no quedó grabando"
    );
    assert_eq!(voice(cx, &shell), Voice::IDLE);
    assert_eq!(live(cx, &shell), [true, true]);

    // Lo demás sigue igual: el dictado no lleva el fallo, y el Wi-Fi se apaga.
    flip(cx, &shell, Control::Wifi);
    cx.run_until_parked();
    assert_eq!(rig.wifi.read(), Ok(Radio::Off));

    // Cuando Hex vuelve a hacer caso, el mismo control funciona y el fallo deja de decirse.
    rig.voice.refuse(false);
    flip(cx, &shell, Control::Meeting);
    cx.run_until_parked();
    assert_eq!(troubled(cx, &shell), [false, false]);
    assert_eq!(faces(cx, &shell)[1], ("Grabando", true));
}

/// Lo que se le pide a Hex puede fallar con el panel ya cerrado: tarda en contestar, y se le
/// pide también desde la barra. Ese fallo espera a que el panel se abra para decirse.
#[gpui::test]
fn a_refusal_that_comes_with_the_panel_closed_waits_to_be_seen(cx: &mut TestAppContext) {
    let (rig, shell) = with(cx, LISTENING);
    rig.voice.refuse(true);
    let toggle = |cx: &mut TestAppContext, panel: Panel| {
        shell.update(cx, |shell, cx| shell.toggle_panel(panel, cx));
        cx.run_until_parked();
    };
    // Se para desde la barra, con todo cerrado.
    flip(cx, &shell, Control::Dictation);
    cx.run_until_parked();
    assert_eq!(troubled(cx, &shell), [true, false]);
    assert_eq!(voice(cx, &shell), LISTENING, "sigue escuchando");
    assert_eq!(
        faces(cx, &shell)[0],
        ("No se pudo", true),
        "encendido: no se pudo parar"
    );

    // Abrir y cerrar otra cosa no se lo lleva.
    toggle(cx, Panel::Notifications);
    toggle(cx, Panel::Notifications);
    assert_eq!(troubled(cx, &shell), [true, false]);
    // Con el panel de control abierto se dice en su pieza; al cerrarlo ya se dijo.
    toggle(cx, Panel::ControlCenter);
    assert_eq!(troubled(cx, &shell), [true, false]);
    toggle(cx, Panel::ControlCenter);
    assert_eq!(troubled(cx, &shell), [false, false]);
}

#[gpui::test]
fn a_hex_that_stops_answering_is_unavailable_until_it_answers_again(cx: &mut TestAppContext) {
    let (rig, shell) = with(cx, LISTENING);
    assert!(shell.read_with(cx, |shell, _| shell.is_dictating()));

    rig.voice.silence(true);
    tick(cx);
    assert_eq!(voice(cx, &shell), Voice::Failed);
    assert_eq!(faces(cx, &shell), UNAVAILABLE);
    assert_eq!(live(cx, &shell), [false, false]);
    assert!(
        !shell.read_with(cx, |shell, _| shell.is_dictating()),
        "la barra no ofrece parar lo que no sabe si sigue"
    );
    flip(cx, &shell, Control::Dictation);
    cx.run_until_parked();
    assert!(rig.voice.asked().is_empty());
    assert_eq!(troubled(cx, &shell), [false, false]);
    tick(cx);
    assert_eq!(voice(cx, &shell), Voice::Failed, "sigue sin contestar");

    rig.voice.silence(false);
    tick(cx);
    assert_eq!(voice(cx, &shell), LISTENING);
    assert_eq!(live(cx, &shell), [true, true]);
}

/// A Hex se le pregunta en segundo plano: una respuesta que salió antes de un clic llega
/// después de él, y ya no vale. Si valiera, el control volvería un momento a «Listo».
#[gpui::test]
fn an_answer_from_before_a_press_does_not_undo_what_the_press_shows(cx: &mut TestAppContext) {
    let (rig, shell) = with(cx, Voice::IDLE);
    let said = Arc::new(Mutex::new(Vec::new()));
    let _watching = cx.update(|cx| {
        let said = said.clone();
        cx.observe(&shell, move |shell, cx| {
            let text = shell.read(cx).voice_face(Kind::Dictation).text;
            said.lock().expect("candado").push(text);
        })
    });
    // Paso a paso hasta que la pregunta ya ha salido y su respuesta aún no ha llegado:
    // `advance_clock` lo haría todo de una vez.
    let reads = rig.voice.reads();
    while rig.voice.reads() == reads {
        if !cx.dispatcher.tick(false) {
            assert!(
                cx.dispatcher.advance_clock_to_next_timer(),
                "no se le llegó a preguntar"
            );
        }
    }
    said.lock().expect("candado").clear();
    // En ese momento se pulsa el control.
    flip(cx, &shell, Control::Dictation);
    cx.run_until_parked();
    let said = said.lock().expect("candado").clone();
    assert!(!said.is_empty());
    assert!(said.iter().all(|text| *text == "Escuchando…"), "{said:?}");
    assert_eq!(voice(cx, &shell), LISTENING);
    assert_eq!(rig.voice.asked(), [Request::ToggleDictation]);
    assert_eq!(rig.voice.reads(), reads + 2, "la de antes y la del clic");
}
