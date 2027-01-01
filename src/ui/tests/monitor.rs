use super::*;

/// La barra dice cuatro cifras del equipo, y de ellas cuelga, centrada, la pieza que las cuenta
/// con más detalle.
#[gpui::test]
fn the_bar_tells_four_readouts_and_the_monitor_hangs_centred_under_them(cx: &mut TestAppContext) {
    let (shell, cx) = open_demo(cx, services());
    for selector in [
        "bar-monitor",
        "bar-monitor-cpu",
        "bar-monitor-ram",
        "bar-monitor-gpu",
        "bar-monitor-ssd",
    ] {
        assert!(painted(cx, selector), "falta {selector}");
    }
    assert!(!painted(cx, "monitor"), "cerrada no se pinta");
    let item = bounds(cx, "bar-monitor");
    assert!(
        item.right() <= bounds(cx, "bar-sound").left(),
        "las cifras van a la izquierda de los iconos"
    );
    // Al pintarlas, la barra dijo dónde quedaron.
    let spot = shell
        .read_with(cx, |shell, _| shell.monitor_spot())
        .expect("la barra lo dijo");
    assert!((spot - f32::from(item.center().x)).abs() <= 0.5);

    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Monitor, cx));
    redraw(cx);
    let sheet = bounds(cx, "monitor");
    assert!(
        (f32::from(sheet.center().x) - spot).abs() <= 0.5,
        "cuelga centrada bajo sus cifras"
    );
    assert!(sheet.top() >= item.bottom(), "y por debajo de la barra");
    assert_eq!(
        f32::from(sheet.size.width),
        layout::layout(1920.0, 1080.0).panel.width
    );
    let expected = shell.read_with(cx, |shell, _| {
        crate::ui::monitor::body(shell, &layout::layout(1920.0, 1080.0)).height
    });
    assert_eq!(f32::from(sheet.size.height), expected);

    // Cada constante lleva su gráfica, a lo ancho de la pieza menos lo que se le guarda a la
    // escala; la del procesador es más alta, y debajo van las barras de sus hilos.
    let pad = layout::MONITOR_PAD.1;
    let [cpu, memory, gpu] = [
        "monitor-chart-cpu",
        "monitor-chart-memory",
        "monitor-chart-gpu",
    ]
    .map(|selector| bounds(cx, selector));
    for chart in [cpu, memory, gpu] {
        assert_eq!(
            f32::from(chart.left()),
            f32::from(sheet.left()) + pad,
            "empieza donde el texto"
        );
        assert_eq!(
            f32::from(chart.size.width),
            f32::from(sheet.size.width) - 2.0 * pad - layout::CHART_SCALE
        );
    }
    assert_eq!(
        f32::from(cpu.size.height),
        layout::CHART.0 + layout::CHART_BASE
    );
    assert_eq!(
        f32::from(memory.size.height),
        layout::CHART.1 + layout::CHART_BASE
    );
    assert_eq!(gpu.size.height, memory.size.height);
    let cores = bounds(cx, "monitor-cores");
    assert!(cpu.bottom() < cores.top() && cores.bottom() < memory.top());
    assert!(memory.bottom() < gpu.top() && gpu.bottom() < sheet.bottom());
}

/// De lo que el equipo no dice no hay gráfica: la pieza se queda con lo demás.
#[gpui::test]
fn only_what_the_machine_tells_gets_a_chart(cx: &mut TestAppContext) {
    let whole = {
        let (_shell, cx) = open_panels(cx, services(), Panel::Monitor);
        bounds(cx, "monitor").size.height
    };
    let quiet = Vitals {
        gpu: None,
        ..data::vitals()
    };
    let services = Services {
        vitals: Arc::new(MemoryVitals::new(quiet)),
        ..services()
    };
    let (_shell, cx) = open_panels(cx, services, Panel::Monitor);
    assert!(painted(cx, "monitor-chart-cpu") && painted(cx, "monitor-chart-memory"));
    assert!(!painted(cx, "monitor-chart-gpu"));
    assert!(
        bounds(cx, "monitor").size.height < whole,
        "sin su grupo, la pieza es más baja"
    );
}

/// El monitor se quita de la barra y se vuelve a poner desde el menú del sistema.
#[gpui::test]
fn the_system_menu_takes_the_monitor_off_the_bar_and_puts_it_back(cx: &mut TestAppContext) {
    let (shell, cx) = open_demo(cx, services());
    let shown = |cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, _| shell.state().settings.system_monitor)
    };
    assert!(shown(cx) && painted(cx, "bar-monitor"));
    let menu = bounds(cx, "system-menu");

    click(cx, "menu-monitor");
    assert!(!shown(cx));
    assert!(
        !painted(cx, "bar-monitor"),
        "sin monitor, la barra no lleva sus cifras"
    );
    assert_eq!(
        bounds(cx, "system-menu"),
        menu,
        "el menú no cambia de tamaño"
    );

    click(cx, "menu-monitor");
    redraw(cx);
    assert!(shown(cx) && painted(cx, "bar-monitor"));
}

/// De un equipo que aún no ha dicho nada, la pieza lo cuenta en vez de salir vacía.
#[gpui::test]
fn a_machine_that_has_said_nothing_yet_gets_a_note(cx: &mut TestAppContext) {
    let services = Services {
        vitals: Arc::new(MemoryVitals::new(Vitals::default())),
        ..services()
    };
    let (_shell, cx) = open_panels(cx, services, Panel::Monitor);
    let sheet = bounds(cx, "monitor");
    let expected = layout::layout(1920.0, 1080.0).monitor(None, &[layout::MonitorLine::Note]);
    assert_eq!(f32::from(sheet.size.height), expected.height);
    assert!(!painted(cx, "monitor-cores"));
}
