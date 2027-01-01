use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

/// Carpeta nueva para cada test.
fn scratch() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let name = format!(
        "lcp-icons-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    std::env::temp_dir().join(name)
}

fn put(path: &Path) {
    fs::create_dir_all(path.parent().expect("carpeta")).expect("crear");
    fs::write(path, "icono").expect("escribir");
}

#[test]
fn an_icon_comes_from_the_users_theme_then_hicolor_then_pixmaps() {
    let data = scratch();
    let themed = data.join("icons/Tema/apps/scalable/uno.svg");
    let fallback = data.join("icons/hicolor/48x48/apps/dos.png");
    let loose = data.join("pixmaps/tres.png");
    let also_fallback = data.join("icons/hicolor/scalable/apps/uno.svg");
    for path in [&themed, &fallback, &loose, &also_fallback] {
        put(path);
    }
    let dirs = [data.clone()];
    assert_eq!(find("uno", &dirs, Some("Tema")), Some(themed.clone()));
    assert_eq!(
        find("uno", &dirs, None),
        Some(also_fallback),
        "sin tema, el de repuesto"
    );
    assert_eq!(find("dos", &dirs, Some("Tema")), Some(fallback));
    assert_eq!(find("tres", &dirs, Some("Tema")), Some(loose));
    assert_eq!(find("cuatro", &dirs, Some("Tema")), None);
    let absolute = themed.to_string_lossy().into_owned();
    assert_eq!(find(&absolute, &dirs, None), Some(themed));
    assert_eq!(find("/no/existe.png", &dirs, None), None);
    fs::remove_dir_all(data).expect("limpiar");
}

#[test]
fn a_drawing_wins_over_a_picture_of_the_same_icon() {
    let data = scratch();
    let (drawing, picture) = (data.join("pixmaps/logo.svg"), data.join("pixmaps/logo.png"));
    put(&picture);
    assert_eq!(
        find("logo", std::slice::from_ref(&data), None),
        Some(picture)
    );
    put(&drawing);
    assert_eq!(
        find("logo", std::slice::from_ref(&data), None),
        Some(drawing)
    );
    fs::remove_dir_all(data).expect("limpiar");
}
