use super::*;
use crate::domain::theme::{Appearance, ThemeKind, Tokens, tokens};

/// Una rejilla de colores: once valores por canal.
fn colors() -> impl Iterator<Item = Color> {
    let steps = || (0..=10).map(|step| step as f32 / 10.0);
    steps().flat_map(move |r| {
        steps().flat_map(move |g| steps().map(move |b| Color { r, g, b, a: 1.0 }))
    })
}

fn grays() -> impl Iterator<Item = Color> {
    (0..=50).map(|step| Color::from_rgb([step as f32 / 50.0; 3]))
}

fn all() -> impl Iterator<Item = Tokens> {
    ThemeKind::ALL.into_iter().flat_map(|kind| {
        Appearance::ALL
            .into_iter()
            .map(move |appearance| tokens(kind, appearance))
    })
}

/// Cada material del tema con los textos que lleva encima.
fn pieces(tokens: &Tokens) -> [(&'static str, Material, Vec<Legend>); 4] {
    let bar = tokens.bar_legends().to_vec();
    [
        ("control", tokens.tile, tokens.tile_legends().to_vec()),
        ("lámina", tokens.sheet, tokens.sheet_legends().to_vec()),
        ("barra con fondo", tokens.bar, bar.clone()),
        ("barra sin fondo", tokens.bar.bared(), bar),
    ]
}

#[test]
fn every_text_reads_over_every_colour_on_every_material() {
    for tokens in all() {
        for (name, material, legends) in pieces(&tokens) {
            let veil = Veil::new(&material, &legends);
            for backdrop in colors() {
                let alpha = veil.at(backdrop);
                assert!(
                    (material.tint.a..=material.tint_ceiling).contains(&alpha),
                    "{name}: cobertura {alpha} fuera de sus límites"
                );
                let ratio = contrast_at(&material, alpha, backdrop, &legends);
                assert!(
                    ratio >= MIN_CONTRAST,
                    "{:?} {:?}, {name}: {ratio:.2}:1 sobre {backdrop:?} con {alpha:.2}",
                    tokens.kind,
                    tokens.appearance
                );
            }
        }
    }
}

#[test]
fn clear_glass_stays_clean_where_the_text_already_reads() {
    let light = tokens(ThemeKind::LiquidGlass, Appearance::Light);
    let veil = Veil::new(&light.tile, &light.tile_legends());
    for sky in [Color::WHITE, Color::hex(0xfa_cd_d2), Color::hex(0xd0_d0_d0)] {
        assert_eq!(veil.at(sky), light.tile.tint.a, "claro sobre {sky:?}");
    }
    let dark = tokens(ThemeKind::LiquidGlass, Appearance::Dark);
    let veil = Veil::new(&dark.tile, &dark.tile_legends());
    for night in [Color::BLACK, Color::hex(0x1e_1c_46), Color::hex(0x30_30_30)] {
        assert_eq!(veil.at(night), dark.tile.tint.a, "oscuro sobre {night:?}");
    }
}

/// Del tinte de serie, donde el fondo ya deja leer, a mucho más donde no.
#[test]
fn the_tint_of_clear_glass_follows_the_backdrop() {
    for appearance in Appearance::ALL {
        let glass = tokens(ThemeKind::LiquidGlass, appearance);
        let veil = Veil::new(&glass.tile, &glass.tile_legends());
        let (least, most) = grays()
            .map(|gray| veil.at(gray))
            .fold((f32::MAX, f32::MIN), |(low, high), alpha| {
                (low.min(alpha), high.max(alpha))
            });
        assert_eq!(least, glass.tile.tint.a);
        assert!(most > least + 0.3, "{appearance:?}: de {least} a {most}");
    }
}

/// Los materiales del vidrio claro, todos con el tinte a la medida de cada punto y con varias
/// formas de la curva: tiene que servir tanto si el tinte aclara como si oscurece.
fn tailored(knees: &[f32]) -> Vec<(String, Material, Vec<Legend>)> {
    let mut cases = Vec::new();
    for appearance in Appearance::ALL {
        let glass = tokens(ThemeKind::LiquidGlass, appearance);
        for &knee in knees {
            for (name, material, legends) in pieces(&glass) {
                let material = Material {
                    tinting: Tinting::Adaptive { knee },
                    ..material
                };
                cases.push((
                    format!("{appearance:?}, {name}, codo {knee}"),
                    material,
                    legends,
                ));
            }
        }
    }
    cases
}

#[test]
fn a_tint_to_measure_reads_whether_it_lightens_or_darkens() {
    for (name, material, legends) in tailored(&[0.0, 0.3, 0.6, 1.0]) {
        let veil = Veil::new(&material, &legends);
        for backdrop in colors() {
            let ratio = contrast_at(&material, veil.at(backdrop), backdrop, &legends);
            assert!(
                ratio >= MIN_CONTRAST,
                "{name}: {ratio:.2}:1 sobre {backdrop:?}"
            );
        }
    }
}

/// Lo oscuro sigue siendo más oscuro que lo claro al otro lado del cristal. Vale entre los dos
/// extremos del codo: con 0 el tinte da un salto justo en su propio color, y con 1 todo lo que
/// pasa del límite queda igual.
#[test]
fn a_tint_to_measure_keeps_the_order_of_lights_and_darks() {
    for (name, material, legends) in tailored(&[0.3, 0.6]) {
        let veil = Veil::new(&material, &legends);
        let mut last = -1.0;
        for gray in grays() {
            let seen = material
                .tint
                .with_alpha(veil.at(gray))
                .over(gray)
                .luminance();
            assert!(seen >= last - 1e-5, "{name}: {seen} tras {last}");
            last = seen;
        }
    }
}

#[test]
fn frosted_glass_asks_for_the_least_tint_that_reads() {
    for appearance in Appearance::ALL {
        let frost = tokens(ThemeKind::Vibrancy, appearance);
        let legends = frost.sheet_legends();
        let veil = Veil::new(&frost.sheet, &legends);
        for backdrop in colors() {
            assert_eq!(
                veil.at(backdrop),
                coverage(&frost.sheet, backdrop, &legends)
            );
        }
    }
}

#[test]
fn coverage_stays_at_the_base_when_the_backdrop_already_helps() {
    let dark = tokens(ThemeKind::Vibrancy, Appearance::Dark);
    let alpha = coverage(&dark.tile, Color::BLACK, &dark.tile_legends());
    assert_eq!(alpha, dark.tile.tint.a);
}
