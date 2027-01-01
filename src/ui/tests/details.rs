//! El detalle de un control, pintado: en la ventana de demostración y en la superficie que
//! cuelga de la barra.

use gpui::Entity;

use super::*;
use crate::domain::audio::RoutesPort;
use crate::domain::detail::Detail;
use crate::ui::control_center;

fn detail(cx: &mut VisualTestContext, shell: &Entity<Shell>) -> Option<Detail> {
    shell.read_with(cx, |shell, _| shell.detail())
}

#[gpui::test]
fn pressing_the_name_of_a_control_opens_its_detail_and_the_rest_step_aside(
    cx: &mut TestAppContext,
) {
    let services = services();
    let wifi = services.wifi.clone();
    let (shell, cx) = open_demo(cx, services);
    assert!(!painted(cx, "detail"));

    // El centro del control cae en su nombre, no en su interruptor.
    click(cx, "control-Wifi");
    assert_eq!(detail(cx, &shell), Some(Detail::Wifi));
    assert!(
        wifi.read().is_ok_and(|radio| radio.is_on()),
        "abrir no apaga"
    );
    assert!(painted(cx, "detail") && painted(cx, "detail-switch"));
    assert!(
        !painted(cx, "control-Wifi") && !painted(cx, "control-Capture"),
        "los controles se apartan"
    );
    let size = cx.update(|window, _| window.viewport_size());
    let layout = layout::layout(f32::from(size.width), f32::from(size.height)).staged();
    let sheet = bounds(cx, "detail");
    assert_eq!(
        (f32::from(sheet.left()), f32::from(sheet.top())),
        (layout.panel.x, layout.panel.y),
        "ocupa el sitio del panel"
    );
    assert_eq!(f32::from(sheet.size.width), layout.panel.width);
    // Las redes que el sistema no conoce esperan plegadas: se pulsa su título para verlas.
    assert!(painted(cx, "detail-row-1") && !painted(cx, "detail-row-2"));
    click(cx, "detail-fold");
    let unfolded = bounds(cx, "detail");
    assert_eq!(
        unfolded.size.height,
        sheet.size.height + px(3.0 * 40.0),
        "la pieza crece con sus tres renglones"
    );
    assert!(bounds(cx, "detail-row-4").bottom() <= unfolded.bottom());
    click(cx, "detail-fold");
    assert!(!painted(cx, "detail-row-2"));

    // La segunda red es conocida: se entra con solo pulsarla.
    click(cx, "detail-row-1");
    let link = Some("Oficina".to_string());
    assert_eq!(wifi.read(), Ok(Radio::On { link }));

    // Su interruptor apaga el Wi-Fi sin salir del detalle, y ya no hay redes que enseñar.
    click(cx, "detail-switch");
    assert_eq!(wifi.read(), Ok(Radio::Off));
    assert_eq!(detail(cx, &shell), Some(Detail::Wifi));
    assert!(painted(cx, "detail-note") && !painted(cx, "detail-row-0"));
    assert!(
        bounds(cx, "detail").size.height < sheet.size.height,
        "la pieza encoge con sus renglones"
    );

    click(cx, "detail-back");
    assert_eq!(detail(cx, &shell), None);
    assert!(painted(cx, "control-Wifi") && !painted(cx, "detail"));
}

#[gpui::test]
fn the_sound_detail_has_the_slider_and_chooses_where_it_plays(cx: &mut TestAppContext) {
    let services = services();
    let routes = services.routes.clone();
    let (shell, cx) = open_demo(cx, services);
    // Sobre el nombre del control: su deslizador y su altavoz hacen lo suyo, no abren nada.
    click(cx, "sound-mute");
    assert_eq!(detail(cx, &shell), None);
    click(cx, "sound-mute");
    let tile = bounds(cx, "control-Sound");
    cx.simulate_click(
        point(tile.left() + px(40.0), tile.top() + px(20.0)),
        Modifiers::none(),
    );
    redraw(cx);
    assert_eq!(detail(cx, &shell), Some(Detail::Sound));

    let size = cx.update(|window, _| window.viewport_size());
    let wanted = layout::layout(f32::from(size.width), f32::from(size.height)).sound_track();
    let track = bounds(cx, "sound-track");
    assert_eq!(
        f32::from(track.left()),
        wanted.x,
        "la misma pista que en el control"
    );
    assert_eq!(f32::from(track.size.width), wanted.width);
    cx.simulate_mouse_down(
        point(track.left() + track.size.width * 0.75, track.center().y),
        MouseButton::Left,
        Modifiers::none(),
    );
    redraw(cx);
    cx.simulate_mouse_up(track.center(), MouseButton::Left, Modifiers::none());
    redraw(cx);
    let level = shell.read_with(cx, |shell, _| shell.state().sound.level.get());
    assert!(level > 0.7 && level < 0.8, "{level}");
    assert_eq!(
        detail(cx, &shell),
        Some(Detail::Sound),
        "mover el volumen no sale"
    );

    // Tres salidas y dos entradas; la segunda salida son los auriculares.
    assert!(painted(cx, "detail-row-4") && !painted(cx, "detail-row-5"));
    click(cx, "detail-row-1");
    let chosen = |routes: &dyn RoutesPort| -> Vec<String> {
        let routes = routes.read().expect("en memoria no falla");
        routes
            .outputs
            .into_iter()
            .chain(routes.inputs)
            .filter(|device| device.selected)
            .map(|device| device.name)
            .collect()
    };
    assert_eq!(chosen(&*routes), ["auriculares", "micro"]);
    click(cx, "detail-row-4");
    assert_eq!(chosen(&*routes), ["auriculares", "micro-usb"]);
}

/// En el escritorio de verdad la pieza del control crece hasta ser la del detalle, y vuelve.
#[gpui::test]
fn the_tile_grows_into_its_detail_and_shrinks_back(cx: &mut TestAppContext) {
    let shell = shell(cx, services(), Mode::Desktop);
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::ControlCenter, cx));
    let view_shell = shell.clone();
    let (view, cx) = cx.add_window_view(|window, cx| {
        let size = window.viewport_size();
        let stage = (f32::from(size.width), f32::from(size.height) + BAR_HEIGHT);
        // Un fotograma cada centésima, como en una pantalla de 100 Hz.
        HangingView::new(
            view_shell,
            stage,
            (0.0, BAR_HEIGHT),
            Pace::Fixed(0.01),
            window,
            cx,
        )
    });
    let behind = Arc::new(wallpaper::generated(96, 54));
    view.update(cx, |view, cx| view.show(behind, cx));
    let frames = |cx: &mut VisualTestContext, count: usize| {
        for _ in 0..count {
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    };
    let unfolded = |cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.unfolded());
    redraw(cx);
    frames(cx, 60);
    let tile = bounds(cx, "control-Wifi");
    assert_eq!(unfolded(cx), 0.0);

    click(cx, "control-Wifi");
    frames(cx, 8);
    let halfway = unfolded(cx);
    assert!((0.2..0.8).contains(&halfway), "a medio camino: {halfway}");
    let growing = bounds(cx, "detail");
    assert!(
        growing.size.width > tile.size.width && growing.size.height > tile.size.height,
        "ya es mayor que el control"
    );
    assert_eq!(growing.origin, tile.origin, "y crece desde donde estaba");
    frames(cx, 60);
    assert_eq!(unfolded(cx), 1.0);
    assert!(!painted(cx, "control-Bluetooth"), "los demás ya no están");
    let size = cx.update(|window, _| window.viewport_size());
    let layout = layout::layout(f32::from(size.width), f32::from(size.height) + BAR_HEIGHT);
    let place = shell.read_with(cx, |shell, _| {
        control_center::detail_place(shell, &layout, Detail::Wifi)
    });
    let sheet = bounds(cx, "detail");
    assert_eq!(f32::from(sheet.size.height), place.sheet.height);
    assert!(sheet.size.height > growing.size.height);

    // Al desplegar las otras redes la pieza crece con ellas, sin saltos.
    click(cx, "detail-fold");
    frames(cx, 4);
    let taller = shell.read_with(cx, |shell, _| {
        control_center::detail_place(shell, &layout, Detail::Wifi)
            .sheet
            .height
    });
    let stretching = f32::from(bounds(cx, "detail").size.height);
    assert!(
        stretching > place.sheet.height && stretching < taller,
        "a medio crecer: {stretching} entre {} y {taller}",
        place.sheet.height
    );
    frames(cx, 60);
    assert_eq!(f32::from(bounds(cx, "detail").size.height), taller);

    // Volver no da saltos: encoge desde donde iba, y los controles vuelven mientras se va.
    click(cx, "detail-back");
    frames(cx, 4);
    let back = unfolded(cx);
    assert!(
        (0.3..1.0).contains(&back),
        "vuelve desde donde estaba: {back}"
    );
    frames(cx, 8);
    assert!(painted(cx, "detail") && painted(cx, "control-Bluetooth"));
    // Y a medio volver se puede abrir otro.
    let sound = bounds(cx, "control-Sound");
    cx.simulate_click(
        point(sound.left() + px(40.0), sound.top() + px(20.0)),
        Modifiers::none(),
    );
    redraw(cx);
    frames(cx, 60);
    assert_eq!(unfolded(cx), 1.0);
    assert_eq!(detail(cx, &shell), Some(Detail::Sound));
    let place = shell.read_with(cx, |shell, _| {
        control_center::detail_place(shell, &layout, Detail::Sound)
    });
    // Este es más bajo que el panel: donde estaban los controles sigue atendiendo al puntero,
    // que al pulsar el de abajo se quedó más allá de la pieza.
    assert!(place.sheet.height < layout.panel.height);
    assert_eq!(
        shell.read_with(cx, |shell, _| control_center::body(shell, &layout)),
        layout.panel
    );
    click(cx, "detail-back");
    frames(cx, 60);
    assert_eq!(unfolded(cx), 0.0);
    assert!(!painted(cx, "detail") && painted(cx, "control-Wifi"));

    // Y uno más alto que el panel atiende al puntero entero.
    click(cx, "control-Capture");
    frames(cx, 60);
    let place = shell.read_with(cx, |shell, _| {
        control_center::detail_place(shell, &layout, Detail::Capture)
    });
    assert!(
        place.sheet.height > layout.panel.height,
        "{} no pasa de {}",
        place.sheet.height,
        layout.panel.height
    );
    assert_eq!(
        shell.read_with(cx, |shell, _| control_center::body(shell, &layout)),
        place.sheet,
        "todo él atiende al puntero"
    );
}

/// Quien pide menos movimiento ve el detalle aparecer ya en su sitio.
#[gpui::test]
fn without_motion_the_detail_shows_in_place(cx: &mut TestAppContext) {
    let (shell, cx) = open_panels(cx, services(), Panel::ControlCenter);
    click(cx, "control-Bluetooth");
    assert_eq!(detail(cx, &shell), Some(Detail::Bluetooth));
    assert!(painted(cx, "detail-row-2") && !painted(cx, "control-Wifi"));
    // El teclado está conectado: pulsarlo lo desconecta.
    click(cx, "detail-row-0");
    let link = shell.read_with(cx, |shell, _| shell.state().bluetooth.clone());
    assert_eq!(link, Radio::On { link: None });
}
