use super::*;

/// Una gráfica en la que cada lectura va 4 px a la derecha de la anterior.
const PLOT: Plot = Plot {
    width: 240.0,
    height: 56.0,
    slots: 61,
    inset: 1.0,
};

#[test]
fn a_share_falls_between_the_top_and_the_bottom_of_the_plot() {
    assert_eq!(PLOT.level(1.0), 1.0);
    assert_eq!(PLOT.level(0.5), 28.0);
    assert_eq!(PLOT.level(0.0), 55.0);
    // Lo que se sale se queda en el borde; lo que no es un número, abajo.
    assert_eq!(
        (PLOT.level(7.0), PLOT.level(-1.0), PLOT.level(f32::NAN)),
        (1.0, 55.0, 55.0)
    );
}

#[test]
fn the_latest_reading_sits_at_the_right_edge_and_each_earlier_one_a_step_to_the_left() {
    assert_eq!(PLOT.step(), 4.0);
    let trace = PLOT.trace(&[0.0, 0.5, 1.0]).expect("hay lecturas");
    assert_eq!(trace.start, Dot { x: 232.0, y: 55.0 });
    let passes: Vec<Dot> = trace.bends.iter().map(|bend| bend.to).collect();
    assert_eq!(
        passes,
        [Dot { x: 236.0, y: 28.0 }, Dot { x: 240.0, y: 1.0 }]
    );
    assert_eq!(trace.end(), Dot { x: 240.0, y: 1.0 });
    assert_eq!(trace.top(), 1.0);
    // Llena, empieza en el borde izquierdo.
    let full = PLOT.trace(&[0.3; 61]).expect("hay lecturas");
    assert_eq!((full.start.x, full.bends.len()), (0.0, 60));
    // Con más lecturas de las que caben, van las últimas.
    let mut long = vec![1.0; 10];
    long.extend([0.0; 61]);
    let latest = PLOT.trace(&long).expect("hay lecturas");
    assert_eq!(
        (latest.start, latest.bends.len(), latest.top()),
        (Dot { x: 0.0, y: 55.0 }, 60, 55.0)
    );
}

#[test]
fn one_reading_is_a_point_and_none_is_nothing() {
    let lone = PLOT.trace(&[0.25]).expect("hay una");
    assert_eq!(
        lone.start,
        Dot {
            x: 240.0,
            y: PLOT.level(0.25)
        }
    );
    assert!(lone.bends.is_empty());
    assert_eq!(lone.end(), lone.start);
    assert_eq!(PLOT.trace(&[]), None);
}

/// Lecturas de mentira, las mismas cada vez: suben, bajan, tocan los bordes y se repiten.
fn readings(seed: u32, count: usize) -> Vec<f32> {
    let mut state = seed;
    (0..count)
        .map(|_| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            ((state >> 16) % 11) as f32 / 10.0
        })
        .collect()
}

#[test]
fn between_two_readings_the_line_never_goes_past_either() {
    for seed in 0..200 {
        let trace = PLOT.trace(&readings(seed, 61)).expect("hay lecturas");
        let mut from = trace.start;
        for bend in &trace.bends {
            let (low, high) = (from.y.min(bend.to.y), from.y.max(bend.to.y));
            // Una curva de Bézier no se sale de entre sus puntos de control.
            for control in [bend.leaving, bend.arriving] {
                assert!(
                    control.y >= low - 1e-3 && control.y <= high + 1e-3,
                    "semilla {seed}: {control:?} entre {from:?} y {:?}",
                    bend.to
                );
            }
            // Y va siempre hacia la derecha.
            assert!(
                from.x < bend.leaving.x
                    && bend.leaving.x < bend.arriving.x
                    && bend.arriving.x < bend.to.x,
                "semilla {seed}: {bend:?}"
            );
            from = bend.to;
        }
    }
}

#[test]
fn the_line_passes_through_each_reading_without_a_corner() {
    let trace = PLOT.trace(&readings(7, 61)).expect("hay lecturas");
    for pair in trace.bends.windows(2) {
        let (into, out) = (pair[0], pair[1]);
        // Llega a la lectura y sale de ella con la misma pendiente.
        let arriving = (into.to.y - into.arriving.y) / (into.to.x - into.arriving.x);
        let leaving = (out.leaving.y - into.to.y) / (out.leaving.x - into.to.x);
        assert!((arriving - leaving).abs() < 1e-3, "{arriving} y {leaving}");
    }
    // Una constante quieta es una recta.
    let flat = PLOT.trace(&[0.4; 20]).expect("hay lecturas");
    let level = flat.start.y;
    assert!(
        flat.bends
            .iter()
            .all(|bend| [bend.leaving.y, bend.arriving.y, bend.to.y] == [level; 3])
    );
}
