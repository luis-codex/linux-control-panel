use super::*;
use crate::domain::layout::Rect;
use crate::domain::memory::{demo, picture};
use crate::domain::workspaces::{WindowBox, Workspace};

fn window(id: &str, width: f32, height: f32) -> WindowBox {
    WindowBox {
        id: id.to_string(),
        class: "visor".to_string(),
        rect: Rect {
            x: 0.0,
            y: 0.0,
            width,
            height,
        },
    }
}

fn spaces(windows: Vec<WindowBox>) -> Workspaces {
    Workspaces::new(vec![Workspace { id: 1, windows }], Some(1))
}

fn want(id: &str, fit: (u32, u32)) -> Wanted {
    Wanted {
        id: id.to_string(),
        fit,
    }
}

#[test]
fn every_named_window_is_asked_for_at_a_quarter_of_its_size() {
    let asked = wanted(
        &spaces(vec![
            window("a", 1896.0, 1022.0),
            window("", 800.0, 600.0),
            window("b", 2.0, 1.0),
        ]),
        DENSITY,
    );
    // La que no tiene nombre no se puede pedir; la diminuta se pide de un px, no de ninguno.
    assert_eq!(asked, [want("a", (474, 256)), want("b", (1, 1))]);
}

/// Una pantalla que pinta las ventanas con más px que el cuarto de siempre las pide así de
/// grandes, redondeando hacia arriba: la imagen nunca se queda corta. Una que las pinta con
/// menos pide el cuarto, y ninguna pide más que un px por px.
#[test]
fn a_screen_that_paints_the_windows_bigger_asks_for_bigger_images() {
    // 2560 × 1600 a escala 2 con miniaturas de 200 px: 200 · 2 / 1280.
    let laptop = density(200.0 * 2.0 / 1280.0);
    assert_eq!(laptop, 0.3125);
    let asked = wanted(&spaces(vec![window("a", 625.0, 746.0)]), laptop);
    assert_eq!(asked, [want("a", (196, 234))], "195,3 y 233,1 hacia arriba");
    // 1920 × 1080 a escala 1: se pintan a un décimo.
    assert_eq!(density(200.0 / 1920.0), DENSITY);
    assert_eq!(density(7.5), 1.0, "ni más que un px por px");
    assert_eq!(density(f32::NAN), DENSITY);
    assert_eq!(
        density(0.0),
        DENSITY,
        "sin saber la pantalla, lo de siempre"
    );
}

#[test]
fn an_image_is_fitted_without_bending_it_and_never_enlarged() {
    assert_eq!(fitted((1896, 1022), (474, 256)), (474, 256));
    assert_eq!(
        fitted((3792, 2044), (474, 256)),
        (474, 256),
        "en doble densidad sale del mismo tamaño"
    );
    assert_eq!(fitted((100, 50), (474, 256)), (100, 50), "no se agranda");
    assert_eq!(fitted((1000, 10), (10, 10)), (10, 1), "ni se queda en nada");
    // El lado que no llena la caja, hacia arriba y sin salirse de ella.
    assert_eq!(fitted((2500, 2981), (196, 234)), (196, 234));
    assert_eq!(fitted((300, 100), (100, 100)), (100, 34));
    assert_eq!(fitted((0, 0), (10, 10)), (1, 1));
}

#[test]
fn the_album_keeps_the_last_image_and_says_when_nothing_changed() {
    let mut album = Album::default();
    assert!(album.is_empty());
    assert!(album.keep(vec![("a".to_string(), picture("a", (8, 6)))]));
    let first = album.get("a").expect("guardada").clone();
    assert!(
        !album.keep(vec![("a".to_string(), picture("a", (8, 6)))]),
        "la misma imagen no es un cambio"
    );
    assert!(album.holds("a", &first), "y no se cambia por otra igual");
    assert!(album.keep(vec![("a".to_string(), picture("a", (9, 6)))]));
    assert!(!album.holds("a", &first));
    assert_eq!(album.len(), 1);
}

#[test]
fn a_closed_window_takes_its_image_with_it() {
    let mut album = Album::default();
    album.keep(vec![
        ("a".to_string(), picture("a", (4, 4))),
        ("b".to_string(), picture("b", (4, 4))),
    ]);
    let left = spaces(vec![window("b", 10.0, 10.0)]);
    assert!(album.retain(&left));
    assert!(album.get("a").is_none() && album.get("b").is_some());
    assert!(!album.retain(&left), "ya no queda nada que tirar");
}

#[test]
fn a_made_up_window_is_always_the_same_and_has_its_size() {
    let one = picture("terminal-12-46", (120, 90));
    assert_eq!(one.dimensions(), (120, 90));
    assert_eq!(one, picture("terminal-12-46", (120, 90)));
    assert!(one.pixels().all(|pixel| pixel.0[3] == 255));
    let corner = *one.get_pixel(0, 0);
    assert!(
        one.pixels().any(|pixel| *pixel != corner),
        "lleva algo dibujado"
    );
    assert_eq!(picture("x", (0, 0)).dimensions(), (1, 1));
}

#[test]
fn the_demo_windows_each_have_a_name_of_their_own() {
    let spaces = demo::workspaces();
    let asked = wanted(&spaces, DENSITY);
    let windows: usize = spaces.list().iter().map(|space| space.windows.len()).sum();
    assert_eq!(asked.len(), windows);
    let mut ids: Vec<&str> = asked.iter().map(|want| want.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(
        ids.len(),
        windows,
        "dos con el mismo nombre compartirían imagen"
    );
}
