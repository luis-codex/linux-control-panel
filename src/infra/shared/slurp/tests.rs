use super::*;

#[test]
fn boxes_are_written_one_per_line_in_whole_pixels() {
    let rects = [
        Rect {
            x: 10.4,
            y: 42.0,
            width: 800.6,
            height: 600.0,
        },
        // Una ventana sin tamaño no se puede pulsar: no va.
        Rect {
            x: 5.0,
            y: 5.0,
            width: 0.0,
            height: 300.0,
        },
        Rect {
            x: -20.0,
            y: 0.0,
            width: 640.0,
            height: 480.0,
        },
    ];
    assert_eq!(boxes(&rects), "10,42 801x600\n-20,0 640x480\n");
    assert_eq!(boxes(&[]), "");
}
