use super::*;

#[test]
fn a_ppm_from_grim_becomes_an_image() {
    let mut bytes = b"P6\n2 1\n255\n".to_vec();
    bytes.extend([255, 0, 0, 0, 0, 255]);
    let image = parse_ppm(bytes).expect("es un PPM");
    assert_eq!(image.dimensions(), (2, 1));
    assert_eq!(image.get_pixel(0, 0).0, [255, 0, 0]);
    assert_eq!(image.get_pixel(1, 0).0, [0, 0, 255]);
}

#[test]
fn comments_and_any_blanks_in_the_header_are_fine() {
    let mut bytes = b"P6 # hecho a mano\n1\t1\n# otro\n255 ".to_vec();
    bytes.extend([10, 20, 30]);
    let image = parse_ppm(bytes).expect("es un PPM");
    assert_eq!(image.get_pixel(0, 0).0, [10, 20, 30]);
}

/// El primer píxel puede valer lo mismo que un blanco: no es parte de la cabecera.
#[test]
fn a_pixel_that_looks_like_a_blank_is_still_a_pixel() {
    let mut bytes = b"P6\n1 1\n255\n".to_vec();
    bytes.extend(*b" \n\t");
    let image = parse_ppm(bytes).expect("es un PPM");
    assert_eq!(image.get_pixel(0, 0).0, [b' ', b'\n', b'\t']);
}

#[test]
fn anything_else_is_refused() {
    assert!(
        parse_ppm(b"P3\n1 1\n255\n1 2 3".to_vec()).is_none(),
        "PPM de texto"
    );
    assert!(parse_ppm(b"P6\n1 1\n65535\n".to_vec()).is_none(), "16 bits");
    assert!(
        parse_ppm(b"P6\n2 2\n255\n123".to_vec()).is_none(),
        "faltan píxeles"
    );
    assert!(parse_ppm(b"P6\n1".to_vec()).is_none(), "cabecera a medias");
    assert!(parse_ppm(b"\x89PNG\r\n".to_vec()).is_none());
    assert!(parse_ppm(Vec::new()).is_none());
}
