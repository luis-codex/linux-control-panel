use image::{Rgb, RgbImage};

use super::without_strip;

/// Cada fila de un tono: la 0 la más oscura.
fn rows(height: u32) -> RgbImage {
    RgbImage::from_fn(3, height, |_, y| Rgb([(y * 40) as u8; 3]))
}

#[test]
fn the_strip_becomes_the_row_right_below_it() {
    let image = without_strip(rows(5), 2);
    let tones: Vec<u8> = (0..5).map(|y| image.get_pixel(1, y).0[0]).collect();
    assert_eq!(tones, [80, 80, 80, 120, 160]);
}

#[test]
fn a_strip_as_tall_as_the_image_leaves_the_last_row() {
    let image = without_strip(rows(3), 9);
    let tones: Vec<u8> = (0..3).map(|y| image.get_pixel(0, y).0[0]).collect();
    assert_eq!(tones, [80, 80, 80]);
    assert_eq!(without_strip(rows(3), 0), rows(3), "sin franja no cambia");
    assert_eq!(without_strip(RgbImage::new(0, 0), 4).dimensions(), (0, 0));
}
