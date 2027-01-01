use rustix::fs::{MemfdFlags, memfd_create};

use super::*;

/// Un archivo en memoria con esos píxeles, cada uno como B, G, R, A.
fn file(pixels: &[[u8; 4]]) -> File {
    let file = File::from(memfd_create("prueba", MemfdFlags::CLOEXEC).expect("hay memfd"));
    let bytes: Vec<u8> = pixels.iter().flatten().copied().collect();
    file.write_all_at(&bytes, 0).expect("se escribe");
    file
}

fn gray(value: u8) -> [u8; 4] {
    [value, value, value, 255]
}

#[test]
fn each_part_stays_in_its_place_and_comes_out_as_red_green_blue() {
    // Arriba, rojo a la izquierda y azul a la derecha; abajo, verde y blanco.
    let (red, blue, green, white) = (
        [10, 20, 200, 255],
        [200, 20, 10, 255],
        [0, 180, 0, 255],
        [255, 255, 255, 255],
    );
    let mut pixels = Vec::new();
    for row in 0..4 {
        for column in 0..8 {
            pixels.push(match (row < 2, column < 4) {
                (true, true) => red,
                (true, false) => blue,
                (false, true) => green,
                (false, false) => white,
            });
        }
    }
    let small = shrink(&file(&pixels), (8, 4), (2, 2), true).expect("cabe");
    assert_eq!(small.dimensions(), (2, 2));
    assert_eq!(small.get_pixel(0, 0).0, [200, 20, 10, 255], "rojo");
    assert_eq!(small.get_pixel(1, 0).0, [10, 20, 200, 255], "azul");
    assert_eq!(small.get_pixel(0, 1).0, [0, 180, 0, 255], "verde");
    assert_eq!(small.get_pixel(1, 1).0, [255, 255, 255, 255], "blanco");
}

#[test]
fn what_falls_in_one_pixel_is_averaged() {
    let source = file(&[gray(0), gray(100), gray(200), gray(100)]);
    let small = shrink(&source, (2, 2), (1, 1), true).expect("cabe");
    assert_eq!(small.get_pixel(0, 0).0, [100, 100, 100, 255]);
}

#[test]
fn a_see_through_window_keeps_its_alpha_and_gets_its_colour_back() {
    // Naranja (255, 128, 0) a medio ver: Wayland lo entrega multiplicado por su alfa.
    let half = [0, 64, 128, 128];
    let small = shrink(&file(&[half, [0, 0, 0, 0]]), (2, 1), (2, 1), false).expect("cabe");
    assert_eq!(small.get_pixel(0, 0).0, [255, 127, 0, 128]);
    assert_eq!(
        small.get_pixel(1, 0).0,
        [0, 0, 0, 0],
        "lo que no se ve, nada"
    );
    // Si el compositor dice que el cuarto byte no es alfa, no se mira.
    let solid = shrink(&file(&[half]), (1, 1), (1, 1), true).expect("cabe");
    assert_eq!(solid.get_pixel(0, 0).0, [128, 64, 0, 255]);
}

/// Más filas de las que se leen de una vez: lo de una tanda no se mezcla con lo de la siguiente.
#[test]
fn a_tall_window_is_read_in_bands_without_losing_rows() {
    let rows = BAND * 3 + 8;
    let pixels: Vec<[u8; 4]> = (0..rows * 2)
        .map(|index| gray(if index / 2 < rows / 2 { 40 } else { 160 }))
        .collect();
    let source = file(&pixels);
    let halves = shrink(&source, (2, rows), (1, 2), true).expect("cabe");
    assert_eq!(halves.get_pixel(0, 0).0, gray(40));
    assert_eq!(halves.get_pixel(0, 1).0, gray(160));
    let whole = shrink(&source, (2, rows), (1, 1), true).expect("cabe");
    assert_eq!(whole.get_pixel(0, 0).0, gray(100));
}

#[test]
fn a_cut_copy_is_an_error_and_a_bigger_size_is_not_obeyed() {
    let source = file(&[gray(7), gray(7)]);
    assert!(
        shrink(&source, (2, 9), (2, 2), true).is_err(),
        "faltan filas"
    );
    assert!(shrink(&source, (0, 5), (1, 1), true).is_err(), "sin ancho");
    let same = shrink(&source, (2, 1), (5, 4), true).expect("cabe");
    assert_eq!(same.dimensions(), (2, 1), "aquí no se agranda");
    assert!(same.pixels().all(|pixel| pixel.0 == gray(7)));
}
