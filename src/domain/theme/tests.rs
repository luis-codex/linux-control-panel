use super::*;
use crate::domain::layout::HAZE_PAD;

/// Fondos lisos extremos: blanco, negro, gris medio y cuatro colores saturados.
const WORST: [Color; 7] = [
    Color::WHITE,
    Color::BLACK,
    Color::hex(0x80_80_80),
    Color::hex(0xff_00_00),
    Color::hex(0x00_ff_00),
    Color::hex(0x00_00_ff),
    Color::hex(0xff_ff_00),
];

fn all() -> impl Iterator<Item = Tokens> {
    ThemeKind::ALL.into_iter().flat_map(|kind| {
        Appearance::ALL
            .into_iter()
            .map(move |appearance| tokens(kind, appearance))
    })
}

fn readable(material: &Material, legends: &[Legend], what: &str) {
    let veil = Veil::new(material, legends);
    for backdrop in WORST {
        let alpha = veil.at(backdrop);
        let ratio = contrast_at(material, alpha, backdrop, legends);
        assert!(
            ratio >= MIN_CONTRAST - 0.01,
            "{what}: {ratio:.2}:1 sobre {backdrop:?} con cobertura {alpha:.2}"
        );
    }
}

#[test]
fn every_text_stays_readable_on_every_glass_over_the_worst_backdrops() {
    for tokens in all() {
        let name = format!("{:?} {:?}", tokens.kind, tokens.appearance);
        readable(
            &tokens.sheet,
            &tokens.sheet_legends(),
            &format!("{name}, lámina"),
        );
        readable(
            &tokens.tile,
            &tokens.tile_legends(),
            &format!("{name}, control"),
        );
        readable(
            &tokens.bar,
            &tokens.bar_legends(),
            &format!("{name}, barra con fondo"),
        );
        readable(
            &tokens.bar.bared(),
            &tokens.bar_legends(),
            &format!("{name}, barra sin fondo"),
        );
    }
}

#[test]
fn text_on_the_bright_fill_is_readable() {
    for tokens in all() {
        for under in [Color::WHITE, Color::BLACK] {
            let fill = tokens.track_fill.over(under);
            assert!(Color::contrast(tokens.on_track_fill, fill) >= MIN_CONTRAST);
        }
    }
}

#[test]
fn the_glyph_of_an_active_toggle_stands_out() {
    for tokens in all() {
        for under in [Color::WHITE, Color::BLACK] {
            let ratio = Color::contrast(tokens.toggle_on_glyph, tokens.toggle_on.over(under));
            assert!(
                ratio >= MIN_GLYPH_CONTRAST,
                "{:?}: {ratio:.2}:1",
                tokens.kind
            );
        }
    }
}

/// El diseño es el mismo: entre un tema y el otro solo cambian el material y su sombra.
#[test]
fn only_the_material_changes_between_themes() {
    for appearance in Appearance::ALL {
        let glass = tokens(ThemeKind::LiquidGlass, appearance);
        let vibrancy = tokens(ThemeKind::Vibrancy, appearance);
        let glass_with_the_other_material = Tokens {
            kind: vibrancy.kind,
            sheet: vibrancy.sheet,
            tile: vibrancy.tile,
            bar: vibrancy.bar,
            shadow: vibrancy.shadow,
            ..glass
        };
        assert_eq!(glass_with_the_other_material, vibrancy);
    }
}

/// Detrás de los controles no va otra pieza: es el fondo, apenas desenfocado, que se funde con lo
/// nítido poco a poco. Con un desenfoque fuerte o con una franja corta se ve como una tarjeta
/// gris pegada detrás.
#[test]
fn the_haze_behind_the_controls_is_no_solid_card() {
    for kind in ThemeKind::ALL {
        for appearance in Appearance::ALL {
            let haze = tokens(kind, appearance).haze;
            assert_eq!(
                haze.blur,
                Blur::Soft,
                "{kind:?} {appearance:?}: lo de detrás se sigue adivinando"
            );
            assert!(
                haze.feather >= 64.0,
                "{kind:?} {appearance:?}: se funde con lo nítido a lo largo de una franja ancha"
            );
            assert!(
                haze.feather > HAZE_PAD && haze.feather <= 2.0 * HAZE_PAD,
                "{kind:?} {appearance:?}: al llegar a los controles va por más de la mitad, sin \
                 estar entero"
            );
            assert!(
                (0.4..=0.65).contains(&haze.body),
                "{kind:?} {appearance:?}: ni entero tapa lo nítido del todo, y aun así se nota"
            );
        }
    }
}

/// Lo que hace que se distingan a simple vista.
#[test]
fn the_two_materials_are_opposites() {
    for appearance in Appearance::ALL {
        let glass = tokens(ThemeKind::LiquidGlass, appearance);
        let vibrancy = tokens(ThemeKind::Vibrancy, appearance);
        for clear in [glass.tile, glass.sheet, glass.bar] {
            assert!(
                clear.lens.is_some() && clear.rim.is_some(),
                "refracción y reflejo en el borde"
            );
            assert_eq!(clear.blur, Blur::Soft, "deja ver el fondo");
            assert!(clear.noise == 0.0 && clear.hairline.is_none());
        }
        for frost in [vibrancy.tile, vibrancy.sheet, vibrancy.bar] {
            assert!(
                frost.lens.is_none() && frost.rim.is_none(),
                "sin refracción ni reflejos"
            );
            assert_eq!(frost.blur, Blur::Strong, "del fondo solo queda color");
            assert_eq!(frost.tinting, Tinting::Even, "y un tinte parejo");
            assert!(
                frost.noise > 0.0 && frost.hairline.is_some(),
                "mate, con grano"
            );
            assert!(
                frost.tint.a > glass.sheet.tint.a + 0.15,
                "más cubriente que el vidrio claro"
            );
        }
    }
}

/// El blanco borra lo que hay detrás y el negro no: el vidrio claro en modo claro solo se
/// blanquea donde hace falta, y en modo oscuro oscurece parejo, como un cristal ahumado.
#[test]
fn clear_glass_whitens_point_by_point_and_darkens_evenly() {
    let light = tokens(ThemeKind::LiquidGlass, Appearance::Light);
    let dark = tokens(ThemeKind::LiquidGlass, Appearance::Dark);
    for (clear, smoked) in [
        (light.tile, dark.tile),
        (light.sheet, dark.sheet),
        (light.bar, dark.bar),
    ] {
        assert!(matches!(clear.tinting, Tinting::Adaptive { .. }));
        assert_eq!(smoked.tinting, Tinting::Even);
    }
}

/// Sin fondo, la barra de menús deja ver el fondo de pantalla tal cual, sea cual sea el tema.
#[test]
fn a_bared_material_lets_the_wallpaper_through_untouched() {
    for tokens in all() {
        let bare = tokens.bar.bared();
        assert!(bare.tint.a == 0.0 && tokens.bar.tint.a > 0.0);
        assert_eq!((bare.clarity, bare.saturation, bare.noise), (1.0, 1.0, 0.0));
        assert!(bare.lens.is_none() && bare.rim.is_none() && bare.hairline.is_none());
        assert_eq!(
            bare.tint.rgb(),
            tokens.bar.tint.rgb(),
            "el tinte, por si hace falta"
        );
    }
}

#[test]
fn light_and_dark_swap_the_ink() {
    for kind in ThemeKind::ALL {
        let light = tokens(kind, Appearance::Light);
        let dark = tokens(kind, Appearance::Dark);
        assert!(light.label.luminance() < 0.1 && dark.label.luminance() > 0.9);
        assert!(light.sheet.tint.luminance() > 0.8 && dark.sheet.tint.luminance() < 0.05);
    }
}

/// En la barra, lo que usa el micrófono va en naranja y grabar la pantalla en rojo: se ven a
/// la vez y no pueden confundirse, ni perderse entre los iconos de siempre.
#[test]
fn the_mic_in_use_is_told_apart_from_recording_the_screen_and_from_plain_icons() {
    for tokens in all() {
        for other in [tokens.alert, tokens.label] {
            let apart = tokens
                .mic
                .rgb()
                .into_iter()
                .zip(other.rgb())
                .map(|(one, another)| (one - another).powi(2))
                .sum::<f32>()
                .sqrt();
            assert!(apart >= 0.3, "{:?} y {other:?}: {apart:.2}", tokens.mic);
        }
        assert_eq!(tokens.mic.a, 1.0, "opaco: va suelto sobre la barra");
    }
}

/// Cada gráfica del monitor lleva su color. Ninguno se confunde con otro, ni con el rojo de
/// avisar, que en un disco quiere decir que se acaba.
#[test]
fn the_chart_colors_are_told_apart_from_each_other_and_from_the_alert() {
    for tokens in all() {
        let Series {
            processor,
            memory,
            graphics,
            storage,
        } = tokens.series;
        let inks = [processor, memory, graphics, storage, tokens.alert];
        for (index, first) in inks.iter().enumerate() {
            for second in &inks[index + 1..] {
                let apart = first
                    .rgb()
                    .into_iter()
                    .zip(second.rgb())
                    .map(|(one, other)| (one - other).powi(2))
                    .sum::<f32>()
                    .sqrt();
                assert!(apart >= 0.3, "{first:?} y {second:?}: {apart:.2}");
            }
        }
        assert_eq!(
            processor, tokens.accent,
            "el del procesador es el de acento"
        );
    }
}

#[test]
fn contrast_matches_the_wcag_reference_values() {
    assert!((Color::contrast(Color::WHITE, Color::BLACK) - 21.0).abs() < 0.01);
    assert!((Color::contrast(Color::hex(0x76_76_76), Color::WHITE) - 4.54).abs() < 0.02);
}

/// Un control a medio cambiar se pinta con el color que hay entre sus dos estados. Sobre
/// cualquier fondo, eso es ir en línea recta de cómo se veía a cómo se verá.
#[test]
fn mixing_two_colors_crosses_what_each_one_covers() {
    let clear = Color::BLACK.with_alpha(0.0);
    let half = clear.mix(Color::WHITE, 0.5);
    assert_eq!(
        half.rgb(),
        [1.0, 1.0, 1.0],
        "un blanco a medias, no un gris"
    );
    assert!((half.a - 0.5).abs() < 1e-6);

    let (dim, lit) = (Color::WHITE.with_alpha(0.2), Color::hex(0x0a_84_ff));
    assert_eq!(dim.mix(lit, 0.0), dim);
    assert_eq!(dim.mix(lit, 1.0), lit);
    assert_eq!(dim.mix(lit, 7.0), lit, "más allá del final no hay nada");
    for base in WORST {
        let (from, to) = (dim.over(base), lit.over(base));
        let seen = dim.mix(lit, 0.25).over(base);
        for (channel, (from, to)) in seen
            .rgb()
            .into_iter()
            .zip(from.rgb().into_iter().zip(to.rgb()))
        {
            let straight = from + (to - from) * 0.25;
            assert!((channel - straight).abs() < 1e-5, "{channel} y {straight}");
        }
    }
}
