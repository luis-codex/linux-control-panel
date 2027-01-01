//! La fila de la voz, pintada: sus dos píldoras en el panel y, en la barra, el indicador del
//! dictado.

use super::*;
use crate::domain::layout::GAP;
use crate::domain::memory::MemoryVoice;
use crate::domain::voice::{Dictation, Meeting, Request, Voice};

/// Los servicios de la demostración con su Hex de mentira a mano, que empieza como diga `voice`.
fn with(voice: Voice) -> (Services, Arc<MemoryVoice>) {
    let mut services = services();
    let hex = Arc::new(MemoryVoice::new(voice));
    services.voice = hex.clone();
    (services, hex)
}

#[gpui::test]
fn the_voice_row_sits_above_the_sound_in_line_with_the_other_pills(cx: &mut TestAppContext) {
    let (_, cx) = open_demo(cx, services());
    let (dictation, meeting) = (
        bounds(cx, "control-Dictation"),
        bounds(cx, "control-Meeting"),
    );
    let (wifi, quiet) = (bounds(cx, "control-Wifi"), bounds(cx, "control-Quiet"));
    // Dos píldoras como las de arriba, cada una en su columna.
    assert_eq!((dictation.left(), dictation.size), (wifi.left(), wifi.size));
    assert_eq!((meeting.left(), meeting.size), (quiet.left(), quiet.size));
    assert_eq!(dictation.top(), meeting.top());
    // Entre lo que había y el sonido, con el mismo hueco que las demás filas.
    let (playing, sound) = (
        bounds(cx, "control-NowPlaying"),
        bounds(cx, "control-Sound"),
    );
    assert_eq!(dictation.top() - playing.bottom(), px(GAP));
    assert_eq!(sound.top() - dictation.bottom(), px(GAP));
    assert_eq!(
        (sound.left(), sound.right()),
        (dictation.left(), meeting.right())
    );
    // Sus discos van donde los de las otras píldoras: igual de grandes, a la misma distancia
    // del borde y a media altura.
    let pairs = [
        ("toggle-Dictation", dictation, "toggle-Wifi", wifi),
        ("toggle-Meeting", meeting, "toggle-Quiet", quiet),
    ];
    for (toggle, tile, model, model_tile) in pairs {
        let (disc, like) = (bounds(cx, toggle), bounds(cx, model));
        assert_eq!(disc.size, like.size, "{toggle}");
        assert_eq!(
            disc.left() - tile.left(),
            like.left() - model_tile.left(),
            "{toggle}"
        );
        assert_eq!(disc.center().y, tile.center().y, "{toggle}");
    }
    // En reposo la barra no dice nada de la voz.
    assert!(!painted(cx, "bar-dictation"));
}

#[gpui::test]
fn each_pill_starts_with_a_click_and_the_bar_stops_only_the_dictation(cx: &mut TestAppContext) {
    let (services, hex) = with(Voice::IDLE);
    let recorder = services.recorder.clone();
    let (shell, cx) = open_demo(cx, services);
    let voice = |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.voice());

    click(cx, "control-Dictation");
    assert_eq!(voice(cx).dictation(), Dictation::Listening);
    assert!(painted(cx, "bar-dictation"));
    // Desde la barra se para sin abrir nada.
    click(cx, "bar-dictation");
    assert_eq!(voice(cx).dictation(), Dictation::Idle);
    assert!(!painted(cx, "bar-dictation"));

    // La reunión no sale en la barra: se graba y se para en su píldora.
    click(cx, "control-Meeting");
    assert_eq!(voice(cx).meeting(), Meeting::Recording);
    assert!(!painted(cx, "bar-meeting") && !painted(cx, "bar-dictation"));
    // El disco de una píldora hace lo mismo que el resto de la pieza.
    click(cx, "toggle-Dictation");
    assert_eq!(voice(cx).dictation(), Dictation::Listening);
    // Parar el dictado desde la barra no para la reunión.
    click(cx, "bar-dictation");
    assert_eq!(
        (voice(cx).dictation(), voice(cx).meeting()),
        (Dictation::Idle, Meeting::Recording)
    );
    click(cx, "toggle-Meeting");
    assert_eq!(voice(cx), Voice::IDLE);

    // Con la pantalla grabándose a la vez, cada indicador va por su lado: el del dictado a la
    // izquierda del de la pantalla, sin pisarse.
    click(cx, "control-Dictation");
    shell.update(cx, |shell, cx| shell.record(false, cx));
    redraw(cx);
    let (dictation, screen) = (bounds(cx, "bar-dictation"), bounds(cx, "bar-recording"));
    assert!(dictation.right() <= screen.left());
    assert_eq!(dictation.size.height, screen.size.height);
    // Parar el dictado no para la grabación, ni mueve su indicador.
    click(cx, "bar-dictation");
    assert_eq!(voice(cx), Voice::IDLE);
    assert!(recorder.is_recording());
    assert_eq!(bounds(cx, "bar-recording"), screen);
    assert_eq!(
        hex.asked(),
        [
            Request::ToggleDictation,
            Request::ToggleDictation,
            Request::RecordMeeting,
            Request::ToggleDictation,
            Request::ToggleDictation,
            Request::StopMeeting,
            Request::ToggleDictation,
            Request::ToggleDictation,
        ]
    );
}

/// En el escritorio de verdad el panel cuelga de la barra y se cierra al pulsar fuera.
#[gpui::test]
fn a_pill_with_nothing_to_ask_does_nothing_and_is_not_a_click_outside(cx: &mut TestAppContext) {
    let (services, hex) = with(Voice::Missing);
    let wifi = services.wifi.clone();
    let (shell, cx) = open_panels(cx, services, Panel::ControlCenter);
    let open = |cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, _| shell.is_open(Panel::ControlCenter))
    };
    click(cx, "control-Dictation");
    click(cx, "toggle-Meeting");
    assert!(hex.asked().is_empty());
    assert!(
        open(cx),
        "pulsar un control que no hace nada no cierra el panel"
    );
    assert!(shell.read_with(cx, |shell, _| {
        !shell.is_troubled(Control::Dictation) && !shell.is_troubled(Control::Meeting)
    }));
    // El resto del panel sigue igual.
    click(cx, "toggle-Wifi");
    assert_eq!(wifi.read(), Ok(Radio::Off));
    assert!(open(cx));
}

#[gpui::test]
fn with_hex_stopped_a_click_starts_it_and_the_next_one_dictates(cx: &mut TestAppContext) {
    let (services, hex) = with(Voice::Stopped);
    let (shell, cx) = open_panels(cx, services, Panel::ControlCenter);
    click(cx, "control-Dictation");
    assert_eq!(hex.asked(), [Request::Start]);
    assert_eq!(shell.read_with(cx, |shell, _| shell.voice()), Voice::IDLE);
    click(cx, "control-Dictation");
    assert_eq!(hex.asked(), [Request::Start, Request::ToggleDictation]);
    assert!(shell.read_with(cx, |shell, _| shell.is_dictating()));
    // Dictar no cierra el panel: sigue ahí mientras el puntero esté en él.
    assert!(shell.read_with(cx, |shell, _| shell.is_open(Panel::ControlCenter)));
}

#[gpui::test]
fn a_click_hex_refuses_is_told_on_that_pill_only(cx: &mut TestAppContext) {
    let (services, hex) = with(Voice::IDLE);
    let (shell, cx) = open_panels(cx, services, Panel::ControlCenter);
    hex.refuse(true);
    click(cx, "control-Meeting");
    assert_eq!(hex.asked(), [Request::RecordMeeting]);
    shell.read_with(cx, |shell, _| {
        assert!(shell.is_troubled(Control::Meeting) && !shell.is_troubled(Control::Dictation));
        assert_eq!(shell.voice(), Voice::IDLE);
    });
    // Las dos siguen pintadas donde estaban, y la otra funciona.
    assert!(painted(cx, "control-Meeting") && painted(cx, "toggle-Meeting"));
    hex.refuse(false);
    click(cx, "control-Dictation");
    assert!(shell.read_with(cx, |shell, _| shell.is_dictating()));
}
