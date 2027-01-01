use std::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::domain::theme::{BarStyle, ThemeKind};

/// Carpeta nueva para cada test, fuera de la configuración real del usuario.
fn scratch() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let name = format!(
        "lcp-settings-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    std::env::temp_dir().join(name)
}

#[test]
fn a_missing_file_gives_the_defaults() {
    let store = FileSettings::new(scratch().join("settings.toml"));
    assert_eq!(
        store.load().expect("sin archivo no hay error"),
        Settings::default()
    );
    assert!(store.persists());
}

#[test]
fn what_is_saved_is_what_is_loaded() {
    let folder = scratch();
    let path = folder.join("deep").join("settings.toml");
    let store = FileSettings::new(path.clone());
    for theme in ThemeKind::ALL {
        for menu_bar in BarStyle::ALL {
            let settings = Settings {
                theme,
                menu_bar,
                ..Settings::default()
            };
            store.save(settings).expect("guardar");
            assert_eq!(store.load().expect("cargar"), settings);
        }
    }
    assert!(
        !path.with_extension("toml.tmp").exists(),
        "no queda el borrador"
    );
    fs::remove_dir_all(folder).expect("limpiar");
}

#[test]
fn a_broken_file_is_an_error_that_names_it() {
    let folder = scratch();
    let path = folder.join("settings.toml");
    fs::create_dir_all(&folder).expect("crear");
    fs::write(&path, "theme = \"aqua\"\n").expect("escribir");
    let error = FileSettings::new(path)
        .load()
        .expect_err("un tema desconocido no se acepta");
    assert!(matches!(error, SettingsError::Parse { .. }));
    assert!(error.to_string().contains("settings.toml"));
    fs::remove_dir_all(folder).expect("limpiar");
}
