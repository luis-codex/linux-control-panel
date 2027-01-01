use image::Rgb;

use super::*;

/// Tres franjas verticales: de un fondo más ancho que la pantalla se pierden los lados.
#[test]
fn cover_fills_the_screen_and_crops_the_overflow_evenly() {
    let stripes = RgbImage::from_fn(300, 100, |x, _| match x / 100 {
        0 => Rgb([255, 0, 0]),
        1 => Rgb([0, 255, 0]),
        _ => Rgb([0, 0, 255]),
    });
    let fitted = cover(&stripes, 50, 50);
    assert_eq!(fitted.dimensions(), (50, 50));
    assert_eq!(fitted.get_pixel(25, 25).0, [0, 255, 0]);
    assert_eq!(
        fitted.get_pixel(2, 25).0,
        [0, 255, 0],
        "el rojo de la izquierda queda fuera"
    );
    assert_eq!(
        fitted.get_pixel(47, 25).0,
        [0, 255, 0],
        "el azul de la derecha queda fuera"
    );
}

#[test]
fn cover_keeps_an_image_that_already_fits() {
    let image = generated(64, 36);
    assert_eq!(cover(&image, 64, 36), image);
}

#[test]
fn cover_never_returns_an_empty_image() {
    assert_eq!(cover(&RgbImage::new(0, 0), 0, 0).dimensions(), (1, 1));
    assert_eq!(cover(&generated(10, 10), 0, 7).dimensions(), (1, 7));
}

#[test]
fn the_generated_wallpaper_has_light_and_dark_areas() {
    let image = generated(320, 180);
    let brightness =
        |pixel: &Rgb<u8>| u32::from(pixel.0[0]) + u32::from(pixel.0[1]) + u32::from(pixel.0[2]);
    let (darkest, lightest) = image
        .pixels()
        .map(brightness)
        .fold((u32::MAX, 0), |(low, high), value| {
            (low.min(value), high.max(value))
        });
    assert!(darkest < 200 && lightest > 650, "de {darkest} a {lightest}");
    assert_eq!(image, generated(320, 180));
}

#[test]
fn the_small_copy_keeps_the_proportions_and_never_grows_an_image() {
    let big = generated(2560, 1440);
    let reduced = small(&big);
    assert_eq!(reduced.dimensions(), (768, 432));
    // Sigue siendo el mismo fondo: cada cuarto tiene la luz que tenía.
    let light = |image: &RgbImage, (left, top): (u32, u32)| {
        let (width, height) = (image.width() / 2, image.height() / 2);
        let sum: u64 = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| image.get_pixel(left * width + x, top * height + y).0)
            .map(|pixel| pixel.iter().map(|channel| u64::from(*channel)).sum::<u64>())
            .sum();
        sum as f64 / f64::from(width * height * 3)
    };
    for quarter in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let (was, is) = (light(&big, quarter), light(&reduced, quarter));
        assert!((was - is).abs() < 1.0, "en {quarter:?}: {was:.1} y {is:.1}");
    }

    let tall = small(&generated(900, 1800));
    assert_eq!(tall.dimensions(), (384, 768));
    let little = generated(640, 360);
    assert_eq!(
        small(&little),
        little,
        "la que ya es pequeña se queda como está"
    );
}
