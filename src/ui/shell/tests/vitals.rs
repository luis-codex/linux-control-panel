use std::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::domain::vitals::{Cpu, EVERY, History, KEPT, Vitals, percent, readouts};

/// Pasa el tiempo que hay entre dos miradas al equipo.
fn tick(cx: &mut TestAppContext) {
    cx.executor().advance_clock(EVERY);
    cx.run_until_parked();
}

/// Lo que diría el equipo de la demostración con su primer núcleo trabajando `busy`: en la barra
/// se lee lo mismo.
fn with_first_core(busy: f32) -> Vitals {
    let mut vitals = demo::vitals();
    if let Some(cpu) = &mut vitals.cpu {
        cpu.cores[0] = busy;
    }
    vitals
}

#[gpui::test]
fn the_machine_is_looked_at_now_and_then_while_the_bar_shows_its_monitor(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    // Al arrancar ya hay algo que enseñar.
    shell.read_with(cx, |shell, _| {
        assert!(shell.shows_monitor());
        assert_eq!(shell.vitals(), &demo::vitals());
    });
    assert_eq!(rig.vitals.reads(), 1);

    let busier = Vitals {
        cpu: Some(Cpu {
            busy: 0.8,
            cores: vec![0.9, 0.7],
            ..Cpu::default()
        }),
        ..demo::vitals()
    };
    rig.vitals.set(busier.clone());
    tick(cx);
    assert_eq!(rig.vitals.reads(), 2);
    shell.read_with(cx, |shell, _| assert_eq!(shell.vitals(), &busier));
    tick(cx);
    assert_eq!(rig.vitals.reads(), 3);
}

#[gpui::test]
fn taking_the_monitor_off_the_bar_stops_looking_and_is_remembered(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    shell.update(cx, |shell, cx| shell.set_system_monitor(false, cx));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| {
        assert!(!shell.shows_monitor());
        assert_eq!(shell.vitals(), &Vitals::default(), "no queda nada viejo");
    });
    assert_eq!(rig.vitals.rests(), 1, "a quien miraba se le dice que ya no");
    assert!(!rig.settings.load().expect("se guardó").system_monitor);
    let reads = rig.vitals.reads();
    tick(cx);
    tick(cx);
    assert_eq!(rig.vitals.reads(), reads, "y no se vuelve a mirar");

    // Sin sus cifras en la barra, su pieza no tiene de dónde colgar.
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Monitor, cx));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| assert!(shell.open_panels().is_empty()));
    // Quitarlo otra vez no molesta a nadie.
    shell.update(cx, |shell, cx| shell.set_system_monitor(false, cx));
    assert_eq!(rig.vitals.rests(), 1);

    shell.update(cx, |shell, cx| shell.set_system_monitor(true, cx));
    cx.run_until_parked();
    assert_eq!(
        rig.vitals.reads(),
        reads + 1,
        "al volver a ponerlo se mira enseguida"
    );
    shell.read_with(cx, |shell, _| assert_eq!(shell.vitals(), &demo::vitals()));
    assert!(rig.settings.load().expect("se guardó").system_monitor);
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Monitor, cx));
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.open_panels(), [Panel::Monitor])
    });
    // Y al quitarlo con su pieza abierta, la pieza se cierra.
    shell.update(cx, |shell, cx| shell.set_system_monitor(false, cx));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| assert!(shell.open_panels().is_empty()));
}

#[gpui::test]
fn a_bar_that_starts_without_its_monitor_never_looks_at_the_machine(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let quiet = Settings {
        system_monitor: false,
        ..Settings::default()
    };
    rig.settings.save(quiet).expect("se guarda");
    let shell = start(cx, rig.services(), Mode::Desktop);
    tick(cx);
    assert_eq!((rig.vitals.reads(), rig.vitals.rests()), (0, 0));
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.vitals(), &Vitals::default())
    });
}

#[gpui::test]
fn the_bar_repaints_only_when_what_is_on_screen_changes(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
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
    // El equipo dice lo mismo que la última vez.
    tick(cx);
    assert!(!repainted(cx));
    // Cambia cuánto trabaja un núcleo, pero no lo que dice la barra.
    rig.vitals.set(with_first_core(0.5));
    tick(cx);
    assert!(!repainted(cx), "la barra dice lo mismo");
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.vitals(), &with_first_core(0.5), "pero queda anotado");
    });
    // Con su pieza abierta sí se pinta: enseña cada núcleo.
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Monitor, cx));
    assert!(repainted(cx));
    rig.vitals.set(with_first_core(0.6));
    tick(cx);
    assert!(repainted(cx));
    // Y cuando cambia una cifra de la barra, también con ella cerrada.
    shell.update(cx, |shell, cx| shell.close_panels(cx));
    repainted(cx);
    let busier = Vitals {
        cpu: Some(Cpu {
            busy: 0.5,
            ..Cpu::default()
        }),
        ..demo::vitals()
    };
    rig.vitals.set(busier);
    tick(cx);
    assert!(repainted(cx));
}

#[gpui::test]
fn resting_the_pointer_on_the_readouts_opens_the_monitor(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    shell.update(cx, |shell, cx| {
        shell.aim("bar-monitor", Panel::Monitor, true, cx);
    });
    shell.read_with(cx, |shell, _| {
        assert!(shell.open_panels().is_empty(), "aún no")
    });
    cx.executor().advance_clock(DWELL);
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.open_panels(), [Panel::Monitor]);
        assert_eq!(shell.hold(), Some(Hold::Hover));
    });
    // La barra dice dónde pintó sus cifras, y de ahí cuelga la pieza.
    shell.update(cx, |shell, cx| shell.place_monitor(1540.0, cx));
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.monitor_spot(), Some(1540.0))
    });
}

#[gpui::test]
fn every_look_is_kept_for_the_charts_even_when_it_says_the_same(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    let trail =
        |cx: &mut TestAppContext| shell.read_with(cx, |shell, _| shell.history().cpu.samples());
    // Al arrancar ya se miró una vez.
    assert_eq!(trail(cx), [0.12]);
    tick(cx);
    tick(cx);
    assert_eq!(
        trail(cx),
        [0.12, 0.12, 0.12],
        "decir lo mismo también es una lectura"
    );
    let changed = Vitals {
        cpu: Some(Cpu {
            busy: 0.8,
            ..Cpu::default()
        }),
        gpu: None,
        ..demo::vitals()
    };
    rig.vitals.set(changed);
    tick(cx);
    shell.read_with(cx, |shell, _| {
        let history = shell.history();
        assert_eq!(history.cpu.last(), Some(0.8));
        assert_eq!(history.memory.len(), 4);
        assert!(
            history.gpu.is_empty(),
            "lo que deja de leerse empieza de nuevo"
        );
    });
    // Al quitar el monitor no queda nada viejo para cuando vuelva.
    shell.update(cx, |shell, cx| shell.set_system_monitor(false, cx));
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.history(), &History::default())
    });
}

#[gpui::test]
fn a_machine_that_remembers_starts_with_its_charts_drawn(cx: &mut TestAppContext) {
    // Lo que recuerda el equipo de la demostración acaba en lo que dice ahora.
    let (past, now) = (demo::history(), demo::vitals());
    assert_eq!(
        (past.cpu.len(), past.memory.len(), past.gpu.len()),
        (KEPT, KEPT, KEPT)
    );
    assert_eq!(past.cpu.last(), now.cpu.as_ref().map(|cpu| cpu.busy));
    assert_eq!(past.memory.last(), now.memory.map(|memory| memory.share()));
    assert_eq!(past.gpu.last(), now.gpu.as_ref().map(|gpu| gpu.busy));

    let wallpaper = Arc::new(wallpaper::generated(64, 36));
    let services = Services::demo(wallpaper, Settings::default(), Appearance::Dark);
    let shell = start(cx, services, Mode::Desktop);
    shell.read_with(cx, |shell, _| {
        let history = shell.history();
        // Lo que recordaba y, detrás, la primera lectura: la más vieja ya no cabe.
        assert_eq!(history.cpu.len(), KEPT);
        assert_ne!(history.cpu, past.cpu);
        assert_eq!(
            readouts(shell.vitals()),
            [("CPU", 12), ("RAM", 63), ("GPU", 8), ("SSD", 50)]
        );
        assert_eq!(history.cpu.last().map(percent), Some(12));
        assert_eq!(history.memory.last().map(percent), Some(63));
        assert_eq!(history.gpu.last().map(percent), Some(8));
    });
    // Quitado y vuelto a poner, empieza otra vez de lo que recuerda.
    shell.update(cx, |shell, cx| shell.set_system_monitor(false, cx));
    shell.update(cx, |shell, cx| shell.set_system_monitor(true, cx));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| assert_eq!(shell.history().cpu.len(), KEPT));
}

#[gpui::test]
fn an_open_monitor_repaints_while_its_charts_move(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Monitor, cx));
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
    repainted(cx);
    // El equipo dice lo mismo, pero es otra lectura: su gráfica crece.
    tick(cx);
    assert!(repainted(cx));
    // Con las gráficas llenas de lo mismo, otra lectura igual no cambia nada de lo que se ve.
    for _ in 0..KEPT {
        tick(cx);
    }
    repainted(cx);
    tick(cx);
    assert!(!repainted(cx));
}
