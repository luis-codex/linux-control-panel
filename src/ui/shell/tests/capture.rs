//! Capturar la pantalla y grabarla: qué se le pide a la pantalla y al grabador, y cuándo.

use std::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::domain::capture::Tweak;
use crate::domain::detail::{Detail, Section};
use crate::domain::layout::Control;
use crate::domain::recording::{Fps, Quality, Recording};
use crate::domain::screen::{Area, RecorderPort};
use crate::ui::shell::capture::CLEARS_IN;

/// Las ventanas que la demostración tiene delante: entre ellas se elige la que se captura.
const WINDOWS: usize = 2;

/// Los botones de cada grupo, por su nombre.
fn ids(sections: &[Section]) -> Vec<(&'static str, Vec<String>)> {
    sections
        .iter()
        .map(|section| {
            let ids = section.rows.iter().map(|row| row.id.clone()).collect();
            (section.heading, ids)
        })
        .collect()
}

fn offered(cx: &mut TestAppContext, shell: &Entity<Shell>) -> Vec<(&'static str, Vec<String>)> {
    ids(&shell.read_with(cx, |shell, _| shell.sections(Detail::Capture)))
}

fn closed(cx: &mut TestAppContext, shell: &Entity<Shell>) -> bool {
    shell.read_with(cx, |shell, _| shell.open_panels().is_empty())
}

/// Abre el detalle de captura y pulsa uno de sus botones.
fn press(cx: &mut TestAppContext, shell: &Entity<Shell>, id: &str) {
    shell.update(cx, |shell, cx| {
        shell.press_control(Some(Detail::Capture), cx);
        shell.pick(id, cx);
    });
    cx.run_until_parked();
}

/// Una zona la marca el usuario con el ratón: tarda más en hacerlo que el panel en quitarse.
#[gpui::test]
fn capturing_a_region_closes_the_panel_and_asks_right_away(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    press(cx, &shell, "shoot-region");
    assert!(closed(cx, &shell));
    assert_eq!(rig.screen.shots(), [(Area::Region, WINDOWS)]);

    // Un botón que no existe no hace nada.
    press(cx, &shell, "otra-cosa");
    assert!(!closed(cx, &shell));
    assert_eq!(rig.screen.captures(), 1);
}

#[gpui::test]
fn the_whole_screen_is_captured_once_the_panel_is_gone(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    press(cx, &shell, "shoot-screen");
    assert!(closed(cx, &shell));
    assert!(rig.screen.shots().is_empty(), "el panel aún se está yendo");
    cx.executor().advance_clock(CLEARS_IN);
    cx.run_until_parked();
    assert_eq!(rig.screen.shots(), [(Area::Screen, WINDOWS)]);

    // Sin nada abierto no hay a qué esperar.
    shell.update(cx, |shell, cx| shell.shoot(Area::Screen, cx));
    cx.run_until_parked();
    assert_eq!(rig.screen.captures(), 2);
}

#[gpui::test]
fn a_window_is_offered_only_where_there_is_one_to_pick(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    assert_eq!(
        offered(cx, &shell)[0],
        (
            "Capturar",
            vec![
                "shoot-screen".to_string(),
                "shoot-region".to_string(),
                "shoot-window".to_string()
            ]
        )
    );
    press(cx, &shell, "shoot-window");
    assert_eq!(rig.screen.shots(), [(Area::Window, WINDOWS)]);

    // En un espacio vacío no hay ventana que elegir.
    rig.workspaces.put(Workspaces::new(Vec::new(), Some(4)));
    cx.run_until_parked();
    cx.executor().advance_clock(SETTLE);
    cx.run_until_parked();
    assert_eq!(offered(cx, &shell)[0].1, ["shoot-screen", "shoot-region"]);
}

#[gpui::test]
fn recording_starts_from_the_detail_and_shows_how_to_stop(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    let recording = |cx: &mut TestAppContext| shell.read_with(cx, |shell, _| shell.is_recording());
    assert_eq!(
        offered(cx, &shell)[1],
        (
            "Grabar",
            vec!["record-screen".to_string(), "record-region".to_string()]
        )
    );

    press(cx, &shell, "record-screen");
    assert!(closed(cx, &shell), "el panel no sale en el vídeo");
    assert!(!recording(cx), "espera a que el panel se quite");
    cx.executor().advance_clock(CLEARS_IN);
    cx.run_until_parked();
    assert!(recording(cx));
    assert_eq!(rig.recorder.runs(), [false]);
    // Mientras se graba, lo único que se ofrece de grabar es parar.
    let sections = shell.read_with(cx, |shell, _| shell.sections(Detail::Capture));
    assert_eq!(
        ids(&sections)[1],
        ("Grabando", vec!["record-stop".to_string()])
    );
    assert!(sections[1].rows[0].lit);

    press(cx, &shell, "record-stop");
    assert!(!recording(cx));
    assert!(!closed(cx, &shell), "parar no quita el panel");

    // Una zona la marca el usuario: no se espera al panel.
    press(cx, &shell, "record-region");
    assert!(closed(cx, &shell) && recording(cx));
    assert_eq!(rig.recorder.runs(), [false, true]);

    // Si la grabación se corta sola, se vuelve a ofrecer grabar.
    rig.recorder.cut();
    assert_eq!(offered(cx, &shell)[1].0, "Grabar");
    // Y parar lo que ya no graba no es un fallo.
    shell.update(cx, |shell, cx| shell.stop_recording(cx));
    cx.run_until_parked();
    assert!(!shell.read_with(cx, |shell, _| shell.is_troubled(Control::Capture)));
}

#[gpui::test]
fn without_a_recorder_the_detail_says_what_is_missing(cx: &mut TestAppContext) {
    let note = |cx: &mut TestAppContext, shell: &Entity<Shell>| {
        shell.read_with(cx, |shell, _| {
            shell
                .detail_note(Detail::Capture)
                .map(|note| note.to_string())
        })
    };
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    assert_eq!(note(cx, &shell), None, "con grabador no hay nada que decir");

    let mut rig = Rig::new();
    rig.recorder = Arc::new(MemoryRecorder::new(false));
    assert!(!rig.recorder.is_available());
    let shell = start(cx, rig.services(), Mode::Desktop);
    assert_eq!(offered(cx, &shell).len(), 1, "solo se ofrece capturar");
    assert!(note(cx, &shell).is_some_and(|note| note.contains("gpu-screen-recorder")));

    // Pedirle que grabe falla, y el control lo dice hasta que se le pide otra cosa.
    let troubled = |cx: &mut TestAppContext| {
        shell.read_with(cx, |shell, _| shell.is_troubled(Control::Capture))
    };
    shell.update(cx, |shell, cx| shell.record(true, cx));
    cx.run_until_parked();
    assert!(troubled(cx));
    assert!(rig.recorder.runs().is_empty());
    shell.update(cx, |shell, cx| shell.shoot(Area::Region, cx));
    assert!(!troubled(cx));
}

#[gpui::test]
fn a_recording_is_made_with_what_the_user_chose(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    let saved = || rig.settings.load().expect("cargar").recording;
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.capture_settings().len()),
        4,
        "calidad, fotogramas, sonido del equipo y micrófono"
    );
    assert_eq!(saved(), Recording::default());

    shell.update(cx, |shell, cx| {
        shell.tweak_recording(Tweak::Quality(Quality::Ultra), cx);
        shell.tweak_recording(Tweak::Fps(Fps::CHOICES[0]), cx);
        shell.tweak_recording(Tweak::Microphone, cx);
    });
    let chosen = Recording {
        quality: Quality::Ultra,
        fps: Fps::CHOICES[0],
        system_audio: true,
        microphone: true,
    };
    // Se guarda con el resto de la elección, y el tema sigue siendo el que era.
    assert_eq!(saved(), chosen);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.state().settings),
        Settings {
            recording: chosen,
            ..Settings::default()
        }
    );

    press(cx, &shell, "record-region");
    assert_eq!(rig.recorder.takes(), [chosen]);

    // Lo que se está grabando ya empezó con los suyos: mientras tanto no se tocan.
    shell.update(cx, |shell, cx| {
        shell.tweak_recording(Tweak::SystemAudio, cx)
    });
    assert_eq!(saved(), chosen);
    press(cx, &shell, "record-stop");
    shell.update(cx, |shell, cx| {
        shell.tweak_recording(Tweak::SystemAudio, cx)
    });
    assert!(!saved().system_audio);

    // Sin con qué grabar no hay ajustes que enseñar.
    let mut bare = Rig::new();
    bare.recorder = Arc::new(MemoryRecorder::new(false));
    let shell = start(cx, bare.services(), Mode::Desktop);
    assert!(shell.read_with(cx, |shell, _| shell.capture_settings().is_empty()));
}

/// La barra dice cuánto lleva la grabación y se pone al día con cada segundo.
#[gpui::test]
fn the_bar_counts_how_long_the_recording_has_been_running(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    let time = |cx: &mut TestAppContext| {
        shell.read_with(cx, |shell, _| {
            shell.recording_time().map(|time| time.to_string())
        })
    };
    let repaints = Arc::new(AtomicU32::new(0));
    let _watching = cx.update(|cx| {
        let repaints = repaints.clone();
        cx.observe(&shell, move |_, _| {
            repaints.fetch_add(1, Ordering::SeqCst);
        })
    });
    let repainted = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        repaints.swap(0, Ordering::SeqCst) > 0
    };
    assert_eq!(time(cx), None);

    rig.recorder.freeze(Duration::from_secs(7));
    press(cx, &shell, "record-region");
    assert_eq!(time(cx).as_deref(), Some("0:07"));
    assert!(repainted(cx));
    assert!(
        !repainted(cx),
        "entre segundo y segundo no hay nada que pintar"
    );

    rig.recorder.freeze(Duration::from_secs(3_725));
    cx.executor().advance_clock(Duration::from_millis(1_100));
    assert!(repainted(cx), "pasó un segundo");
    assert_eq!(time(cx).as_deref(), Some("1:02:05"));

    // Si la grabación se corta sola, la barra se entera en un segundo y deja de contar.
    rig.recorder.cut();
    cx.executor().advance_clock(Duration::from_millis(1_100));
    assert!(repainted(cx));
    assert_eq!(time(cx), None);
    cx.executor().advance_clock(Duration::from_secs(5));
    assert!(!repainted(cx), "sin grabación no hay cuenta");

    // Y con la siguiente vuelve a contar.
    press(cx, &shell, "record-region");
    assert!(repainted(cx));
    cx.executor().advance_clock(Duration::from_millis(1_100));
    assert!(repainted(cx));
}
