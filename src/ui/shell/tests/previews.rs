use std::time::Duration;

use gpui::{AsyncApp, BackgroundExecutor};

use super::*;
use crate::domain::layout::Rect;
use crate::domain::previews::{PreviewsPort, Wanted};
use crate::domain::workspaces::{WindowBox, Workspace};

fn kept(shell: &Entity<Shell>, cx: &mut TestAppContext) -> usize {
    shell.read_with(cx, |shell, _| shell.previews().len())
}

/// Las ventanas se retratan al abrir la vista de los espacios, no antes: nadie las mira.
#[gpui::test]
fn opening_the_spaces_view_asks_for_every_window_once(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    assert!(rig.previews.asked().is_empty());
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Workspaces, cx));
    cx.run_until_parked();
    let asked = rig.previews.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].len(), 6, "las seis ventanas de los tres espacios");
    assert_eq!(kept(&shell, cx), 6);
}

/// Apuntar a los espacios de la barra ya las pide: cuando la vista se abre, un momento después,
/// están hechas y no se piden otra vez.
#[gpui::test]
fn pointing_at_the_spaces_gets_the_pictures_before_the_view_opens(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    shell.update(cx, |shell, cx| {
        shell.aim("bar-spaces", Panel::Workspaces, true, cx)
    });
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| assert!(shell.open_panels().is_empty()));
    assert_eq!((rig.previews.asked().len(), kept(&shell, cx)), (1, 6));
    cx.executor().advance_clock(DWELL);
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| assert!(shell.is_open(Panel::Workspaces)));
    assert_eq!(rig.previews.asked().len(), 1);
}

/// Si el puntero se va sin abrir nada, lo pedido entonces ya no vale para la próxima vez.
#[gpui::test]
fn pictures_asked_for_while_pointing_are_not_reused_later(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    shell.update(cx, |shell, cx| {
        shell.aim("bar-spaces", Panel::Workspaces, true, cx);
        shell.aim("bar-spaces", Panel::Workspaces, false, cx);
    });
    cx.run_until_parked();
    assert_eq!(rig.previews.asked().len(), 1);
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Workspaces, cx));
    cx.run_until_parked();
    assert_eq!(rig.previews.asked().len(), 2);
}

/// Con la vista abierta, una ventana que se abre, se cierra o se mueve se retrata de nuevo, y de
/// la que se cerró no se guarda nada.
#[gpui::test]
fn a_window_change_with_the_view_open_takes_the_pictures_again(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Workspaces, cx));
    cx.run_until_parked();
    let fewer: Vec<Workspace> = demo::workspaces()
        .list()
        .iter()
        .cloned()
        .map(|mut space| {
            if space.id == 3 {
                space.windows.truncate(1);
            }
            space
        })
        .collect();
    rig.workspaces.put(Workspaces::new(fewer, Some(1)));
    cx.executor().advance_clock(SETTLE);
    cx.run_until_parked();
    let asked = rig.previews.asked();
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[1].len(), 4);
    assert_eq!(kept(&shell, cx), 4);
    shell.read_with(cx, |shell, _| assert!(shell.is_open(Panel::Workspaces)));
}

/// Con la vista cerrada, los cambios de ventanas no retratan nada.
#[gpui::test]
fn window_changes_with_the_view_closed_take_no_pictures(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    rig.workspaces.put(demo::workspaces().switched_to(2));
    cx.executor().advance_clock(SETTLE);
    cx.run_until_parked();
    assert_eq!(space(&shell, cx), Some(2));
    assert!(rig.previews.asked().is_empty());
}

/// Un escritorio que no sabe retratar ventanas.
struct NoCamera;

impl crate::domain::previews::PreviewsPort for NoCamera {
    fn capture(
        &self,
        _: &[crate::domain::previews::Wanted],
    ) -> Result<Vec<(String, image::RgbaImage)>, ServiceError> {
        Err(ServiceError::Failed {
            command: "wayland".to_string(),
            detail: "el compositor no ofrece la copia".to_string(),
        })
    }
}

/// Sin imágenes la vista se abre igual, con lo que sabe de cada ventana.
#[gpui::test]
fn a_desktop_without_pictures_still_opens_the_view(cx: &mut TestAppContext) {
    let mut services = Rig::new().services();
    services.previews = Arc::new(NoCamera);
    let shell = start(cx, services, Mode::Desktop);
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Workspaces, cx));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| {
        assert!(shell.is_open(Panel::Workspaces));
        assert!(shell.previews().is_empty());
        assert_eq!(shell.state().workspaces.list().len(), 3);
    });
}

/// La demostración tiene sus servicios en memoria: las imágenes están desde el principio.
#[gpui::test]
fn the_demo_has_its_pictures_from_the_start(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let services = rig.services();
    let (state, _) = State::read(&services);
    let shell = cx.new(|cx| Shell::new(services, state, Mode::Demo, cx));
    assert_eq!(kept(&shell, cx), 6);
}

/// Una cámara que tarda, como la de verdad: mientras retrata las ventanas corre el reloj de la
/// prueba, y con él pasa todo lo que tocaba en ese rato.
struct SlowCamera {
    camera: MemoryPreviews,
    takes: Duration,
    clock: BackgroundExecutor,
}

impl SlowCamera {
    fn new(takes: Duration, cx: &TestAppContext) -> Self {
        Self {
            camera: MemoryPreviews::default(),
            takes,
            clock: cx.executor(),
        }
    }
}

impl PreviewsPort for SlowCamera {
    fn capture(&self, wanted: &[Wanted]) -> Result<Vec<(String, image::RgbaImage)>, ServiceError> {
        self.clock.advance_clock(self.takes);
        self.camera.capture(wanted)
    }
}

/// Hace `act` cuando el reloj de la prueba haya corrido `after`.
fn later(cx: &mut TestAppContext, after: Duration, act: impl FnOnce(&mut AsyncApp) + 'static) {
    cx.spawn(move |mut cx: AsyncApp| async move {
        cx.background_executor().timer(after).await;
        act(&mut cx);
    })
    .detach();
}

/// Cuántas ventanas enseña la barra entre todos los espacios.
fn windows(shell: &Entity<Shell>, cx: &mut TestAppContext) -> usize {
    shell.read_with(cx, |shell, _| {
        let spaces = shell.state().workspaces.list();
        spaces.iter().map(|space| space.windows.len()).sum()
    })
}

/// Pulsar una ficha con la tanda de imágenes a medias: cuando esta acaba, la barra sigue
/// marcando el espacio al que se fue, que es el que hay en pantalla.
#[gpui::test]
fn a_space_chosen_while_the_windows_are_pictured_stays_marked(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let services = Services {
        previews: Arc::new(SlowCamera::new(Duration::from_millis(400), cx)),
        ..rig.services()
    };
    let shell = start(cx, services, Mode::Desktop);
    // El puntero llega a las fichas, con lo que se piden las imágenes, y 150 ms después pulsa
    // la del espacio 2.
    shell.update(cx, |shell, cx| {
        shell.aim("bar-spaces", Panel::Workspaces, true, cx)
    });
    let chooser = shell.clone();
    later(cx, Duration::from_millis(150), move |cx| {
        chooser.update(cx, |shell, cx| shell.switch_workspace(2, cx));
    });
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_secs(60));
    cx.run_until_parked();
    let desktop = rig.workspaces.read().expect("está en memoria");
    assert_eq!(desktop.active(), Some(2), "el escritorio cambió de espacio");
    assert_eq!(
        space(&shell, cx),
        Some(2),
        "y la barra marca el que hay en pantalla"
    );
}

/// El puntero solo cruza las fichas y, con la tanda a medias, el escritorio cambia por su
/// cuenta: se cierran dos ventanas y se pasa al espacio 2 con el teclado. Lo que la barra supo
/// entonces no lo deshace la tanda al acabar.
#[gpui::test]
fn a_desktop_change_while_the_windows_are_pictured_is_not_undone(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let services = Services {
        previews: Arc::new(SlowCamera::new(Duration::from_millis(300), cx)),
        ..rig.services()
    };
    let shell = start(cx, services, Mode::Desktop);
    shell.update(cx, |shell, cx| {
        shell.aim("bar-spaces", Panel::Workspaces, true, cx);
        shell.aim("bar-spaces", Panel::Workspaces, false, cx);
    });
    let fewer: Vec<Workspace> = demo::workspaces()
        .list()
        .iter()
        .cloned()
        .map(|mut space| {
            if space.id == 3 {
                space.windows.truncate(1);
            }
            space
        })
        .collect();
    let desktop = rig.workspaces.clone();
    later(cx, Duration::from_millis(100), move |_| {
        desktop.put(Workspaces::new(fewer, Some(2)));
    });
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_secs(60));
    cx.run_until_parked();
    assert_eq!(
        (space(&shell, cx), windows(&shell, cx)),
        (Some(2), 4),
        "el espacio que hay en pantalla y las ventanas que quedan"
    );
    assert!(
        kept(&shell, cx) <= 4,
        "de una ventana que se cerró no se guarda la imagen"
    );
}

/// Lo pedido al apuntar vale para la vista que se abre un momento después. Si esa vez no llegó
/// a abrirse, la que se abra más tarde retrata las ventanas como están entonces.
#[gpui::test]
fn pictures_asked_for_while_pointing_do_not_serve_a_view_opened_much_later(
    cx: &mut TestAppContext,
) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    // El puntero llega a las fichas y, antes de que la vista se abra, pulsa la del espacio 2.
    shell.update(cx, |shell, cx| {
        shell.aim("bar-spaces", Panel::Workspaces, true, cx)
    });
    cx.executor().advance_clock(DWELL / 2);
    cx.run_until_parked();
    shell.update(cx, |shell, cx| shell.switch_workspace(2, cx));
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_secs(30 * 60));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| assert!(shell.open_panels().is_empty()));
    assert_eq!((rig.previews.asked().len(), kept(&shell, cx)), (1, 6));
    // Media hora después hay una ventana más, y el puntero sigue sobre las fichas.
    let mut spaces = demo::workspaces().list().to_vec();
    spaces[1].windows.push(WindowBox {
        id: "editor-966-46".to_string(),
        class: "editor".to_string(),
        rect: Rect {
            x: 966.0,
            y: 46.0,
            width: 942.0,
            height: 1022.0,
        },
    });
    rig.workspaces.put(Workspaces::new(spaces, Some(2)));
    cx.executor().advance_clock(SETTLE);
    cx.run_until_parked();
    assert_eq!(windows(&shell, cx), 7);
    // Se pulsa el botón de la vista, que va en el mismo elemento de la barra que las fichas.
    shell.update(cx, |shell, cx| shell.press(Panel::Workspaces, cx));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| assert!(shell.is_open(Panel::Workspaces)));
    assert_eq!(
        (rig.previews.asked().len(), kept(&shell, cx)),
        (2, 7),
        "las ventanas se retratan como están ahora"
    );
}
