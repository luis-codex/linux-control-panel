use super::*;
use crate::domain::memory::MemoryPreviews;

/// En la vista de los espacios cada ventana enseña su imagen, en su sitio; de la que no hay
/// imagen, una placa.
#[gpui::test]
fn each_window_shows_its_picture_and_a_plate_when_there_is_none(cx: &mut TestAppContext) {
    let blind = data::workspaces().list()[2].windows[1].id.clone();
    let services = Services {
        previews: Arc::new(MemoryPreviews::without(&[&blind])),
        ..services()
    };
    let (shell, cx) = open_panels(cx, services, Panel::Workspaces);
    for selector in [
        "space-1-picture-0",
        "space-1-picture-1",
        "space-2-picture-0",
        "space-3-picture-0",
        "space-3-plate-1",
        "space-3-picture-2",
    ] {
        assert!(painted(cx, selector), "falta {selector}");
    }
    assert!(!painted(cx, "space-3-picture-1") && !painted(cx, "space-1-plate-0"));
    shell.read_with(cx, |shell, _| assert_eq!(shell.previews().len(), 5));
    // Las dos ventanas del primer espacio van una al lado de la otra, dentro de su miniatura.
    let (left, right) = (
        bounds(cx, "space-1-picture-0"),
        bounds(cx, "space-1-picture-1"),
    );
    let thumb = bounds(cx, "space-1");
    assert!(
        left.right() <= right.left(),
        "{left:?} y {right:?} se montan"
    );
    assert!(left.left() >= thumb.left() && right.right() <= thumb.right());
}

#[gpui::test]
fn the_demo_shows_the_pictures_too(cx: &mut TestAppContext) {
    let (_, cx) = open_demo(cx, services());
    assert!(painted(cx, "space-1-picture-0") && painted(cx, "space-3-picture-2"));
}
