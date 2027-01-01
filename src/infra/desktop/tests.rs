use super::*;

#[test]
fn the_front_window_class_is_read_from_hyprctl() {
    let json = r#"{"address": "0x55d1", "class": "com.mitchellh.ghostty", "title": "zsh"}"#;
    assert_eq!(
        active_class(json),
        Some(Some("com.mitchellh.ghostty".to_string()))
    );
    assert_eq!(
        active_class("{}"),
        Some(None),
        "sin ventana en primer plano"
    );
    assert_eq!(active_class(r#"{"class": ""}"#), Some(None));
    assert_eq!(active_class("Invalid"), None);
}

#[test]
fn the_active_wallpaper_is_read_from_a_hyprctl_line() {
    let path = active_line("HDMI-A-1: /home/ana/Imágenes/fondo de pantalla (6).jpg");
    assert_eq!(
        path,
        Some(PathBuf::from(
            "/home/ana/Imágenes/fondo de pantalla (6).jpg"
        ))
    );
    assert_eq!(active_line("no wallpapers active"), None);
    assert_eq!(active_line("HDMI-A-1: relativo.jpg"), None);
}

#[test]
fn a_program_that_is_not_installed_is_not_launched() {
    let desktop = HyprlandDesktop::default();
    let command = ["no-existe-este-programa".to_string()];
    assert_eq!(
        desktop.launch(&command, false),
        Err(ServiceError::Missing("no-existe-este-programa".to_string()))
    );
    assert!(desktop.launch(&[], false).is_err());
}

/// Lanza un programa de verdad, inofensivo, y espera a ver su efecto.
#[test]
fn a_launched_program_runs_on_its_own() {
    let mark = std::env::temp_dir().join(format!("lcp-launch-{}", std::process::id()));
    let command = ["touch".to_string(), mark.to_string_lossy().into_owned()];
    HyprlandDesktop::default()
        .launch(&command, false)
        .expect("lanzar");
    let appeared = (0..200).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(10));
        mark.exists()
    });
    assert!(appeared, "el programa lanzado no llegó a ejecutarse");
    fs::remove_file(mark).expect("limpiar");
}

#[test]
fn a_wallpaper_given_by_hand_is_used_and_decoded_once() {
    let path = std::env::temp_dir().join(format!("lcp-wallpaper-{}.png", std::process::id()));
    RgbImage::from_pixel(8, 4, image::Rgb([10, 20, 30]))
        .save(&path)
        .expect("guardar");
    let desktop = HyprlandDesktop::new(Some(path.clone()));
    let first = desktop.wallpaper().expect("leer").expect("hay fondo");
    assert_eq!(first.dimensions(), (8, 4));
    let again = desktop.wallpaper().expect("leer").expect("hay fondo");
    assert!(
        Arc::ptr_eq(&first, &again),
        "mientras no cambie es la misma imagen"
    );
    fs::remove_file(path).expect("limpiar");
    assert!(
        HyprlandDesktop::new(Some("/no/existe.png".into()))
            .wallpaper()
            .is_err()
    );
}
