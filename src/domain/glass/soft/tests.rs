use image::RgbImage;

use super::*;
use crate::domain::theme::Blur;

fn flat(color: [u8; 3]) -> Backdrop {
    Backdrop::new(RgbImage::from_pixel(240, 160, image::Rgb(color)), 1.0)
}

const PIECE: Piece = Piece {
    x: 20,
    y: 20,
    width: 200,
    height: 120,
    radius: 30.0,
};

/// «Más suave» no es desenfocar menos: es no tapar del todo lo nítido. Por dentro el fondo
/// desenfocado se queda en el cuerpo que se le pide, y hacia el borde se va igual.
#[test]
fn a_haze_never_covers_more_than_its_body() {
    let haze_of = |body: f32| Haze {
        blur: Blur::Soft,
        feather: 20.0,
        body,
    };
    let image = haze(
        &flat([40, 90, 200]),
        PIECE,
        &haze_of(0.5),
        f32::NEG_INFINITY,
        1.0,
    );
    let middle = image.get_pixel(100, 60).0;
    assert_eq!(middle[3], 128, "en medio tapa la mitad");
    assert_eq!(image.get_pixel(0, 60).0[3], 0, "y en el borde, nada");
    let row: Vec<u8> = (0..100).map(|x| image.get_pixel(x, 60).0[3]).collect();
    assert!(row.windows(2).all(|pair| pair[0] <= pair[1]));
    assert!(row.iter().all(|alpha| *alpha <= 128));

    let whole = haze(
        &flat([40, 90, 200]),
        PIECE,
        &haze_of(1.0),
        f32::NEG_INFINITY,
        1.0,
    );
    assert_eq!(whole.get_pixel(100, 60).0[3], 255);
    let none = haze(
        &flat([40, 90, 200]),
        PIECE,
        &haze_of(0.0),
        f32::NEG_INFINITY,
        1.0,
    );
    assert!(none.pixels().all(|pixel| pixel.0[3] == 0));
}

#[test]
fn a_shade_is_one_colour_that_fades_out_towards_every_edge() {
    let tint = Color::hex(0x10_20_30);
    let image = shade(PIECE, tint, 0.5, 16.0);
    assert_eq!(image.dimensions(), (PIECE.width, PIECE.height));
    for pixel in image.pixels() {
        assert_eq!(&pixel.0[..3], &[0x10, 0x20, 0x30]);
    }
    assert_eq!(
        image.get_pixel(100, 60).0[3],
        128,
        "por dentro, lo que se pide"
    );
    for (x, y) in [(0, 60), (199, 60), (100, 0), (100, 119), (0, 0)] {
        assert!(
            image.get_pixel(x, y).0[3] <= 2,
            "en el borde ({x}, {y}) no queda nada"
        );
    }
    let inward: Vec<u8> = (0..20).map(|x| image.get_pixel(x, 60).0[3]).collect();
    assert!(inward.windows(2).all(|pair| pair[0] <= pair[1]));
}
