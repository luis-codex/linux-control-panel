//! El detalle de captura, pintado: sus botones y lo que dice la barra mientras se graba.

use super::*;
use crate::domain::detail::Detail;
use crate::domain::memory::MemoryScreen;
use crate::domain::recording::{Fps, Quality, Recording};
use crate::domain::screen::Area;

#[gpui::test]
fn the_capture_button_opens_its_choices_and_the_bar_says_when_it_records(cx: &mut TestAppContext) {
    let services = services();
    let recorder = services.recorder.clone();
    let (shell, cx) = open_demo(cx, services);
    assert!(!painted(cx, "bar-recording"));

    click(cx, "control-Capture");
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.detail()),
        Some(Detail::Capture)
    );
    // Capturar: la pantalla, una zona o una ventana. Grabar: la pantalla o una zona.
    for button in [
        "capture-shoot-screen",
        "capture-shoot-region",
        "capture-shoot-window",
        "capture-record-screen",
        "capture-record-region",
    ] {
        assert!(painted(cx, button), "{button}");
    }
    assert!(!painted(cx, "capture-record-stop") && !painted(cx, "detail-note"));
    assert_eq!(
        bounds(cx, "capture-shoot-screen").left(),
        bounds(cx, "capture-record-screen").left(),
        "los de un grupo quedan debajo de los del anterior"
    );
    let sheet = bounds(cx, "detail");
    assert!(bounds(cx, "capture-record-region").bottom() <= sheet.bottom());

    click(cx, "capture-record-screen");
    assert!(recorder.is_recording());
    assert!(painted(cx, "capture-record-stop") && !painted(cx, "capture-record-screen"));
    assert_eq!(
        bounds(cx, "detail").size.height,
        sheet.size.height,
        "la pieza no cambia de tamaño"
    );
    assert!(painted(cx, "bar-recording"), "la barra dice que se graba");

    // Desde la barra se para sin abrir nada.
    click(cx, "bar-recording");
    assert!(!recorder.is_recording());
    assert!(!painted(cx, "bar-recording") && painted(cx, "capture-record-screen"));

    click(cx, "detail-back");
    assert!(painted(cx, "control-Capture") && !painted(cx, "detail"));
}

#[gpui::test]
fn picking_what_to_capture_takes_the_panel_out_of_the_picture(cx: &mut TestAppContext) {
    let mut services = services();
    let screen = Arc::new(MemoryScreen::new(None));
    services.screen = screen.clone();
    let (shell, cx) = open_panels(cx, services, Panel::ControlCenter);
    click(cx, "control-Capture");
    assert!(painted(cx, "capture-shoot-region"));
    click(cx, "capture-shoot-region");
    assert!(shell.read_with(cx, |shell, _| shell.open_panels().is_empty()));
    assert_eq!(screen.shots(), [(Area::Region, 2)]);
}

#[gpui::test]
fn the_recording_settings_sit_under_the_buttons_and_change_with_a_click(cx: &mut TestAppContext) {
    let services = services();
    let (recorder, store) = (services.recorder.clone(), services.settings.clone());
    let (shell, cx) = open_demo(cx, services);
    click(cx, "control-Capture");
    for name in [
        "capture-quality-medium",
        "capture-quality-high",
        "capture-quality-very-high",
        "capture-quality-ultra",
        "capture-fps-30",
        "capture-fps-60",
        "capture-fps-120",
        "capture-system-audio",
        "capture-microphone",
    ] {
        assert!(painted(cx, name), "{name}");
    }
    // Van bajo los botones, dentro de la pieza y sin salirse por los lados.
    let sheet = bounds(cx, "detail");
    let (first, last) = (
        bounds(cx, "capture-quality-medium"),
        bounds(cx, "capture-microphone"),
    );
    assert!(first.top() >= bounds(cx, "capture-record-screen").bottom());
    assert!(first.left() > sheet.left() && last.bottom() <= sheet.bottom());
    assert!(bounds(cx, "capture-quality-ultra").right() < sheet.right());
    // Los de una pista son igual de anchos y van uno tras otro.
    assert_eq!(
        first.size.width,
        bounds(cx, "capture-quality-very-high").size.width
    );
    assert_eq!(first.right(), bounds(cx, "capture-quality-high").left());

    click(cx, "capture-quality-ultra");
    click(cx, "capture-fps-30");
    click(cx, "capture-microphone");
    click(cx, "capture-system-audio");
    let chosen = Recording {
        quality: Quality::Ultra,
        fps: Fps::CHOICES[0],
        system_audio: false,
        microphone: true,
    };
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.state().settings.recording),
        chosen
    );
    assert_eq!(store.load().expect("cargar").recording, chosen);

    // Mientras se graba siguen a la vista, pero no se tocan, y la pieza no cambia de tamaño.
    click(cx, "capture-record-screen");
    assert!(recorder.is_recording());
    assert_eq!(bounds(cx, "detail").size.height, sheet.size.height);
    click(cx, "capture-quality-medium");
    click(cx, "capture-microphone");
    assert_eq!(store.load().expect("cargar").recording, chosen);
    // La barra dice cuánto lleva: su indicador ya no es solo el botón de parar.
    assert!(painted(cx, "bar-recording-time"));
    assert!(bounds(cx, "bar-recording").size.width > bounds(cx, "bar-search").size.width);
}
