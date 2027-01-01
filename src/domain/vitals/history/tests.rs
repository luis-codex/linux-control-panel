use super::*;
use crate::domain::vitals::{Cpu, Gpu, Memory};

#[test]
fn a_trail_keeps_the_latest_readings_oldest_first() {
    let mut trail = Trail::default();
    assert!(trail.is_empty() && trail.last().is_none());
    trail.push(0.2);
    trail.push(0.5);
    assert_eq!(trail.samples(), [0.2, 0.5]);
    assert_eq!((trail.len(), trail.last()), (2, Some(0.5)));
    // Cuando ya no caben, se caen las más viejas.
    let long = Trail::of((0..KEPT + 3).map(|index| index as f32 / 100.0));
    assert_eq!(long.len(), KEPT);
    assert_eq!(long.samples().first().copied(), Some(0.03));
    assert_eq!(long.last(), Some((KEPT + 2) as f32 / 100.0));
    trail.clear();
    assert!(trail.is_empty());
}

#[test]
fn a_reading_out_of_range_is_drawn_inside_the_chart() {
    let trail = Trail::of([-0.5, 1.5, f32::NAN, f32::INFINITY, 0.4]);
    assert_eq!(trail.samples(), [0.0, 1.0, 0.0, 0.0, 0.4]);
}

/// Lo que dice un equipo con el procesador a `cpu`, `memory` de cada cien de memoria usados y,
/// si la tiene, la gráfica a `gpu`.
fn reading(cpu: f32, memory: u64, gpu: Option<f32>) -> Vitals {
    Vitals {
        cpu: Some(Cpu {
            busy: cpu,
            ..Cpu::default()
        }),
        memory: Some(Memory {
            total: 100,
            used: memory,
            ..Memory::default()
        }),
        gpu: gpu.map(|busy| Gpu {
            busy,
            ..Gpu::default()
        }),
        disks: Vec::new(),
    }
}

#[test]
fn every_look_at_the_machine_adds_a_reading_of_each_vital() {
    let mut history = History::default();
    history.note(&reading(0.1, 40, Some(0.3)));
    history.note(&reading(0.2, 50, Some(0.6)));
    assert_eq!(history.cpu.samples(), [0.1, 0.2]);
    assert_eq!(history.memory.samples(), [0.4, 0.5]);
    assert_eq!(history.gpu.samples(), [0.3, 0.6]);
    // Lo que una vez no se pudo leer empieza de nuevo: no se junta lo de antes con lo de
    // después.
    history.note(&reading(0.3, 60, None));
    assert!(history.gpu.is_empty());
    history.note(&reading(0.4, 70, Some(0.9)));
    assert_eq!(history.gpu.samples(), [0.9]);
    assert_eq!((history.cpu.len(), history.memory.len()), (4, 4));
    // De un equipo que no dice nada no queda nada.
    history.note(&Vitals::default());
    assert_eq!(history, History::default());
}

#[test]
fn a_full_chart_spans_two_minutes() {
    assert_eq!(SPAN, Duration::from_secs(120));
    assert_eq!(SPAN, EVERY * (KEPT as u32 - 1));
    assert_eq!(lapse(SPAN), "2 min");
    assert_eq!(lapse(SPAN / 2), "1 min");
    assert_eq!(lapse(Duration::from_secs(45)), "45 s");
    assert_eq!(lapse(Duration::from_secs(90)), "90 s");
    assert_eq!(lapse(Duration::from_secs(5400)), "90 min");
    assert_eq!(lapse(Duration::from_secs(7200)), "2 h");
}
