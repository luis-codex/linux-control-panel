use image::{Rgb, RgbImage};

use super::shape::RoundedRect;
use super::*;
use crate::domain::theme::{Appearance, Haze, ThemeKind, Veil, tokens};

const SCREEN: (u32, u32) = (320, 240);

fn flat(color: [u8; 3]) -> Backdrop {
    Backdrop::new(RgbImage::from_pixel(SCREEN.0, SCREEN.1, Rgb(color)), 1.0)
}

/// Mitad izquierda negra, mitad derecha blanca.
fn split() -> Backdrop {
    let image = RgbImage::from_fn(SCREEN.0, SCREEN.1, |x, _| {
        if x < SCREEN.0 / 2 {
            Rgb([0, 0, 0])
        } else {
            Rgb([255, 255, 255])
        }
    });
    Backdrop::new(image, 1.0)
}

fn checkerboard(square: u32) -> Backdrop {
    let image = RgbImage::from_fn(SCREEN.0, SCREEN.1, |x, y| {
        if (x / square + y / square).is_multiple_of(2) {
            Rgb([255, 255, 255])
        } else {
            Rgb([0, 0, 0])
        }
    });
    Backdrop::new(image, 1.0)
}

fn piece() -> Piece {
    Piece {
        x: 60,
        y: 40,
        width: 200,
        height: 120,
        radius: 24.0,
    }
}

fn spread(image: &image::RgbaImage, x: std::ops::Range<u32>, y: u32) -> u8 {
    let values: Vec<u8> = x.map(|column| image.get_pixel(column, y).0[0]).collect();
    values.iter().max().copied().unwrap_or(0) - values.iter().min().copied().unwrap_or(0)
}

#[test]
fn the_shape_measures_from_the_nearest_edge() {
    let shape = RoundedRect::new(200.0, 120.0, 24.0);
    assert_eq!(shape.edge(100.0, 60.0).distance, 60.0);
    let top = shape.edge(100.0, 2.0);
    assert_eq!((top.distance, top.normal), (2.0, [0.0, -1.0]));
    let corner = shape.edge(1.0, 1.0);
    assert!(
        corner.distance < 0.0,
        "la esquina del rectángulo queda fuera del arco"
    );
    assert!(corner.normal[0] < 0.0 && corner.normal[1] < 0.0);
}

/// El canto de una pieza no lleva puntos negros. En claro el cristal líquido no se afina: la
/// franja del canto mide cero, y dividir por ella daba un color sin valor, que se pintaba negro
/// en los puntos a medio cubrir de las esquinas.
#[test]
fn no_point_of_a_piece_comes_out_black_over_a_light_backdrop() {
    let backdrop = flat([250, 200, 205]);
    for theme in ThemeKind::ALL {
        for appearance in Appearance::ALL {
            let tokens = tokens(theme, appearance);
            for material in [&tokens.tile, &tokens.sheet, &tokens.bar] {
                for scale in [1.0, 2.0] {
                    let even = Coverage::Even(material.tint.a);
                    let image = render(&backdrop, piece(), material, even, scale);
                    let black = image
                        .pixels()
                        .filter(|pixel| {
                            pixel.0[3] > 0 && pixel.0[..3].iter().all(|part| *part < 16)
                        })
                        .count();
                    assert_eq!(black, 0, "{theme:?} {appearance:?} a escala {scale}");
                }
            }
        }
    }
}

#[test]
fn corners_are_transparent_and_the_middle_is_opaque() {
    let glass = tokens(ThemeKind::LiquidGlass, Appearance::Dark).tile;
    let image = render(
        &flat([90, 120, 200]),
        piece(),
        &glass,
        Coverage::Even(glass.tint.a),
        1.0,
    );
    assert_eq!(image.dimensions(), (200, 120));
    assert_eq!(image.get_pixel(0, 0).0[3], 0);
    assert_eq!(image.get_pixel(199, 119).0[3], 0);
    assert_eq!(image.get_pixel(100, 60).0[3], 255);
    assert_eq!(image.get_pixel(100, 0).0[3], 255);
}

#[test]
fn a_flat_backdrop_comes_out_as_the_tint_over_it() {
    let glass = tokens(ThemeKind::LiquidGlass, Appearance::Dark).tile;
    let image = render(
        &flat([128, 128, 128]),
        piece(),
        &glass,
        Coverage::Even(0.5),
        1.0,
    );
    let expected = glass.tint.with_alpha(0.5).over(Color::hex(0x80_80_80));
    let middle = image.get_pixel(100, 60).0;
    for (channel, want) in expected.rgb().into_iter().enumerate() {
        assert!((f32::from(middle[channel]) / 255.0 - want).abs() < 0.01);
    }
}

/// El borde derecho de la pieza queda 8 px dentro de la mitad blanca.
#[test]
fn the_lens_shows_at_the_edge_what_lies_further_inside() {
    let tile = tokens(ThemeKind::LiquidGlass, Appearance::Dark).tile;
    let over_the_cut = Piece {
        x: 40,
        y: 40,
        width: 128,
        height: 120,
        radius: 24.0,
    };
    let bent = render(&split(), over_the_cut, &tile, Coverage::Even(0.0), 1.0);
    let straight = render(
        &split(),
        over_the_cut,
        &Material { lens: None, ..tile },
        Coverage::Even(0.0),
        1.0,
    );
    let (bent_edge, straight_edge) = (bent.get_pixel(125, 60).0, straight.get_pixel(125, 60).0);
    assert!(
        straight_edge[1] > 200,
        "sin lente el canto es blanco: {straight_edge:?}"
    );
    assert!(
        bent_edge[1] < 110,
        "con lente se ve el negro de más adentro: {bent_edge:?}"
    );
    assert!(
        bent_edge[2] > bent_edge[0],
        "el azul se dobla menos que el rojo: {bent_edge:?}"
    );
    assert!(bent.get_pixel(60, 60).0[1] < 8);
}

/// La luz viene de arriba a la izquierda: el reflejo se recoge en esa esquina y en la contraria.
#[test]
fn the_rim_glints_at_the_corner_facing_the_light_and_at_the_opposite_one() {
    let glass = tokens(ThemeKind::LiquidGlass, Appearance::Dark).tile;
    let image = render(
        &flat([60, 60, 60]),
        piece(),
        &glass,
        Coverage::Even(glass.tint.a),
        1.0,
    );
    // Los cuatro puntos caen en el filo, a mitad de cada esquina redondeada.
    let at = |x: u32, y: u32| image.get_pixel(x, y).0[0];
    let (lit, opposite, others, face) = (
        at(7, 7),
        at(192, 112),
        [at(192, 7), at(7, 112)],
        at(100, 60),
    );
    assert!(
        lit > opposite + 40,
        "hacia la luz {lit}, al otro lado {opposite}"
    );
    for other in others {
        assert!(
            opposite > other + 40,
            "al otro lado {opposite}, de perfil {other}"
        );
        assert!(
            other > face + 10,
            "todo el filo se distingue: {other} sobre {face}"
        );
    }
}

#[test]
fn vibrancy_has_no_rim_and_no_lens() {
    let frost = tokens(ThemeKind::Vibrancy, Appearance::Dark).sheet;
    let image = render(
        &flat([60, 60, 60]),
        piece(),
        &Material {
            noise: 0.0,
            hairline: None,
            ..frost
        },
        Coverage::Even(frost.tint.a),
        1.0,
    );
    assert_eq!(image.get_pixel(100, 1).0, image.get_pixel(100, 60).0);
}

#[test]
fn strong_blur_leaves_only_colour_where_soft_blur_keeps_shapes() {
    let backdrop = checkerboard(32);
    let soft = tokens(ThemeKind::LiquidGlass, Appearance::Dark).tile;
    let strong = Material {
        noise: 0.0,
        ..tokens(ThemeKind::Vibrancy, Appearance::Dark).sheet
    };
    let clear = render(&backdrop, piece(), &soft, Coverage::Even(0.0), 1.0);
    let matte = render(&backdrop, piece(), &strong, Coverage::Even(0.0), 1.0);
    assert!(
        spread(&clear, 60..140, 60) > 120,
        "el vidrio claro deja intuir el fondo"
    );
    assert!(
        spread(&matte, 60..140, 60) < 6,
        "el esmerilado lo deja liso"
    );
}

/// Media de la celda de 8 px que empieza en (`x`, `y`): lo mismo que mide `needed_coverage`.
fn cell(image: &image::RgbaImage, x: u32, y: u32) -> Color {
    let mut sum = [0.0_f32; 3];
    for row in y..y + 8 {
        for column in x..x + 8 {
            let pixel = image.get_pixel(column, row).0;
            sum = [
                sum[0] + f32::from(pixel[0]),
                sum[1] + f32::from(pixel[1]),
                sum[2] + f32::from(pixel[2]),
            ];
        }
    }
    Color::from_rgb(sum.map(|channel| channel / (64.0 * 255.0)))
}

fn hard_backdrops() -> [Backdrop; 5] {
    [
        flat([0, 0, 0]),
        flat([255, 255, 255]),
        split(),
        checkerboard(4),
        checkerboard(32),
    ]
}

#[test]
fn the_tint_rises_until_the_text_reads() {
    for kind in ThemeKind::ALL {
        for appearance in Appearance::ALL {
            let tokens = tokens(kind, appearance);
            let legends = tokens.sheet_legends();
            let veil = Veil::new(&tokens.sheet, &legends);
            for (index, backdrop) in hard_backdrops().iter().enumerate() {
                let coverage = Coverage::for_pieces(backdrop, &[piece()], &veil, 1.0);
                let quiet = Material {
                    noise: 0.0,
                    ..tokens.sheet
                };
                let image = render(backdrop, piece(), &quiet, coverage, 1.0);
                // Zona de texto: lejos del canto.
                for (x, y) in [(32, 32), (96, 56), (160, 80), (104, 24), (64, 88)] {
                    let glass = cell(&image, x, y);
                    for legend in legends {
                        let ratio = Color::contrast(legend.ink, legend.fill.over(glass));
                        assert!(
                            ratio >= 4.4,
                            "{kind:?} {appearance:?}, fondo {index}: {ratio:.2}:1 en ({x}, {y})"
                        );
                    }
                }
            }
        }
    }
}

/// Donde el tinte va a la medida de cada punto, el texto lee píxel a píxel y no solo de media.
#[test]
fn glass_tinted_point_by_point_reads_on_every_pixel_of_its_face() {
    let tokens = tokens(ThemeKind::LiquidGlass, Appearance::Light);
    let legends = tokens.tile_legends();
    let veil = Veil::new(&tokens.tile, &legends);
    let shape = RoundedRect::new(200.0, 120.0, 24.0);
    for (index, backdrop) in hard_backdrops().iter().enumerate() {
        let coverage = Coverage::for_pieces(backdrop, &[piece()], &veil, 1.0);
        assert!(matches!(coverage, Coverage::Each(_)));
        let image = render(backdrop, piece(), &tokens.tile, coverage, 1.0);
        for (x, y, pixel) in image.enumerate_pixels() {
            // El filo lleva el reflejo, y ahí no va texto.
            if shape.edge(x as f32 + 0.5, y as f32 + 0.5).distance < 4.0 {
                continue;
            }
            let glass = Color::from_rgb([0, 1, 2].map(|c| f32::from(pixel.0[c]) / 255.0));
            for legend in legends {
                let ratio = Color::contrast(legend.ink, legend.fill.over(glass));
                assert!(ratio >= 4.5, "fondo {index}: {ratio:.2}:1 en ({x}, {y})");
            }
        }
    }
}

/// Donde el fondo ya deja leer, el vidrio claro no lo tapa más que con su tinte de serie; el
/// esmerilado lleva en toda la pieza el tinte de su peor punto.
#[test]
fn clear_glass_tints_only_where_the_text_needs_it() {
    let light = tokens(ThemeKind::LiquidGlass, Appearance::Light);
    let veil = Veil::new(&light.tile, &light.tile_legends());
    let image = render(&split(), piece(), &light.tile, Coverage::Each(&veil), 1.0);
    // La pieza va de x = 60 a 260 y el corte está en x = 160: su mitad derecha cae en lo blanco.
    let (over_black, over_white) = (image.get_pixel(40, 60).0, image.get_pixel(160, 60).0);
    assert_eq!(over_white, [255, 255, 255, 255], "sobre blanco, limpio");
    assert!(
        (130..200).contains(&over_black[1]),
        "sobre negro, lo justo para leer: {over_black:?}"
    );

    let frost = tokens(ThemeKind::Vibrancy, Appearance::Light);
    let veil = Veil::new(&frost.tile, &frost.tile_legends());
    let coverage = Coverage::for_pieces(&split(), &[piece()], &veil, 1.0);
    assert!(matches!(coverage, Coverage::Even(alpha) if alpha > frost.tile.tint.a));
}

/// Colores de la pieza sobre un fondo liso: el centro de la cara y seis puntos a `inset` px del
/// borde, por dentro.
fn face_and_edge(material: &Material, veil: &Veil, inset: u32) -> ([u8; 4], Vec<[u8; 4]>) {
    let backdrop = flat([220, 170, 190]);
    let coverage = Coverage::for_pieces(&backdrop, &[piece()], veil, 1.0);
    let image = render(&backdrop, piece(), material, coverage, 1.0);
    let near = [
        (100, inset),
        (100, 119 - inset),
        (inset, 60),
        (199 - inset, 60),
        (60, inset),
        (140, 119 - inset),
    ];
    let edge = near.map(|(x, y)| image.get_pixel(x, y).0).to_vec();
    (image.get_pixel(100, 60).0, edge)
}

/// El cristal no lleva sombras por dentro. En claro, pasado el filo, toda la cara tiene el mismo
/// color. En oscuro el canto es más fino: sobre un fondo claro solo gana luz, y pasada esa franja
/// la cara es igual de plana.
#[test]
fn the_glass_has_no_shade_inside_its_edge() {
    for appearance in Appearance::ALL {
        let tokens = tokens(ThemeKind::LiquidGlass, appearance);
        for (name, material, legends) in [
            ("control", tokens.tile, tokens.tile_legends().to_vec()),
            ("lámina", tokens.sheet, tokens.sheet_legends().to_vec()),
        ] {
            let veil = Veil::new(&material, &legends);
            let band = thin_band(&material).ceil() as u32;
            let (face, beyond) = face_and_edge(&material, &veil, band.max(3));
            for color in beyond {
                assert_eq!(
                    color, face,
                    "{appearance:?}, {name}: pasado el canto, plano"
                );
            }
            if band == 0 {
                continue;
            }
            let (face, inside) = face_and_edge(&material, &veil, 3);
            for color in inside {
                assert!(
                    (0..3).all(|c| color[c] > face[c]),
                    "{appearance:?}, {name}: el canto {color:?} gana luz sobre la cara {face:?}"
                );
            }
        }
    }
}

#[test]
fn only_dark_clear_glass_thins_at_the_edge() {
    let band = |kind, appearance| thin_band(&tokens(kind, appearance).tile);
    assert!(band(ThemeKind::LiquidGlass, Appearance::Dark) > 0.0);
    assert_eq!(band(ThemeKind::LiquidGlass, Appearance::Light), 0.0);
    for appearance in Appearance::ALL {
        assert_eq!(band(ThemeKind::Vibrancy, appearance), 0.0);
    }
}

#[test]
fn the_same_piece_renders_the_same_twice() {
    let frost = tokens(ThemeKind::Vibrancy, Appearance::Light).sheet;
    let backdrop = checkerboard(4);
    assert_eq!(
        render(&backdrop, piece(), &frost, Coverage::Even(0.7), 1.0).into_raw(),
        render(&backdrop, piece(), &frost, Coverage::Even(0.7), 1.0).into_raw()
    );
}

fn mist(blur: Blur) -> Haze {
    Haze {
        blur,
        feather: 20.0,
        body: 1.0,
    }
}

/// Una pieza que no cuelga de nada.
const NO_CEILING: f32 = f32::NEG_INFINITY;

/// El fondo desenfocado no es una tarjeta: no tiene canto, se funde con lo nítido.
#[test]
fn the_haze_has_no_edge_and_is_whole_a_feather_in() {
    let image = haze(
        &flat([200, 40, 40]),
        piece(),
        &mist(Blur::Strong),
        NO_CEILING,
        1.0,
    );
    let middle = image.height() / 2;
    let alphas: Vec<u8> = (0..40).map(|x| image.get_pixel(x, middle).0[3]).collect();
    assert!(alphas[0] < 8, "en el borde no hay nada: {}", alphas[0]);
    assert!(
        alphas.windows(2).all(|pair| pair[0] <= pair[1]),
        "gana cuerpo sin escalones hacia atrás"
    );
    assert!(
        alphas[10] > 60 && alphas[10] < 200,
        "a media franja va a medias"
    );
    assert!(
        alphas[14] < 255 && alphas[21] == 255,
        "entero al acabar la franja"
    );
    let steps = alphas.windows(2).map(|pair| pair[1] - pair[0]).max();
    assert!(
        steps.is_some_and(|step| step < 24),
        "sin saltos que se vean"
    );
    assert_eq!(image.get_pixel(0, 0).0[3], 0, "las esquinas, transparentes");
}

#[test]
fn the_haze_shows_what_is_behind_blurred_and_untinted() {
    let flat_red = haze(
        &flat([200, 40, 40]),
        piece(),
        &mist(Blur::Medium),
        NO_CEILING,
        1.0,
    );
    assert_eq!(flat_red.get_pixel(100, 60).0, [200, 40, 40, 255]);
    let board = checkerboard(16);
    let centre = |blur: Blur| {
        let image = haze(&board, piece(), &mist(blur), NO_CEILING, 1.0);
        spread(&image, 80..120, 60)
    };
    assert!(centre(Blur::Soft) > centre(Blur::Medium));
    assert!(centre(Blur::Medium) > centre(Blur::Strong));
}

/// El del panel de control se sale de la pantalla por arriba y por la derecha.
#[test]
fn a_haze_that_runs_off_the_screen_still_renders() {
    let off = Piece {
        x: SCREEN.0 as i32 - 100,
        y: -30,
        width: 180,
        height: 120,
        radius: 40.0,
    };
    let image = haze(
        &flat([10, 120, 200]),
        off,
        &mist(Blur::Medium),
        NO_CEILING,
        1.0,
    );
    assert_eq!(image.get_pixel(90, 60).0, [10, 120, 200, 255]);
}

/// Lo que cuelga de la barra no se pinta sobre ella, y tampoco acaba en un corte justo debajo:
/// hacia la barra se va como hacia sus bordes.
#[test]
fn the_haze_fades_out_towards_what_it_hangs_from() {
    let piece = piece();
    let ceiling = piece.y as f32 + 30.0;
    let image = haze(&flat([200, 40, 40]), piece, &mist(Blur::Soft), ceiling, 1.0);
    let middle = image.width() / 2;
    let alphas: Vec<u8> = (0..image.height())
        .map(|row| image.get_pixel(middle, row).0[3])
        .collect();
    assert!(
        alphas[..30].iter().all(|alpha| *alpha == 0),
        "por encima no hay nada"
    );
    assert!(alphas[30] < 8, "justo debajo, casi nada: {}", alphas[30]);
    assert!(
        alphas[30..60].windows(2).all(|pair| pair[0] <= pair[1]),
        "y gana cuerpo hacia abajo sin escalones"
    );
    assert!(
        alphas[40] > 60 && alphas[40] < 200,
        "a media franja va a medias: {}",
        alphas[40]
    );
    assert_eq!(alphas[51], 255, "entero una franja más abajo");
    let free = haze(
        &flat([200, 40, 40]),
        piece,
        &mist(Blur::Soft),
        NO_CEILING,
        1.0,
    );
    assert_eq!(
        free.get_pixel(middle, 25).0[3],
        255,
        "sin nada de lo que colgar, ahí ya estaba entero"
    );
}

#[test]
fn a_wash_is_one_colour_that_fades_out_at_the_bottom() {
    let tint = Color::hex(0x10_20_30);
    let image = wash(4, 34, tint, 0.5, 8);
    for (_, row, pixel) in image.enumerate_pixels() {
        assert_eq!(&pixel.0[..3], &[0x10, 0x20, 0x30], "fila {row}");
    }
    assert_eq!(image.get_pixel(0, 0).0[3], 128);
    assert_eq!(
        image.get_pixel(0, 25).0[3],
        128,
        "entero hasta que empieza a irse"
    );
    assert_eq!(image.get_pixel(0, 33).0[3], 0, "y acaba en nada");
    let tail: Vec<u8> = (25..34).map(|row| image.get_pixel(0, row).0[3]).collect();
    assert!(tail.windows(2).all(|pair| pair[0] >= pair[1]));
}

/// Repartida entre hilos o pintada de un tirón, la imagen es la misma punto por punto.
#[test]
fn an_image_painted_in_bands_is_the_one_painted_in_one_go() {
    let pixel = |column: u32, row: u32| {
        Rgba([
            (column * 7 + row) as u8,
            (row * 13) as u8,
            (column ^ row) as u8,
            (column + row * 3) as u8,
        ])
    };
    // De las que no merecen un segundo hilo a las que se reparten entre todos, con filas que
    // no caben justas en las bandas.
    for (width, height) in [(1, 1), (7, 3), (64, 64), (301, 157), (640, 409), (3, 2000)] {
        let banded = paint::image(width, height, pixel);
        let whole = RgbaImage::from_fn(width, height, pixel);
        assert_eq!(banded.dimensions(), (width, height));
        assert!(banded == whole, "{width}×{height}");
    }
    assert_eq!(paint::image(0, 40, pixel).dimensions(), (0, 40));
    assert_eq!(paint::image(40, 0, pixel).dimensions(), (40, 0));
}
