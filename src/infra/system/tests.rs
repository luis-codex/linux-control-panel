use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

const ARCH: &str = "NAME=\"Arch Linux\"\nPRETTY_NAME=\"Arch Linux\"\nID=arch\nBUILD_ID=rolling\nLOGO=archlinux-logo\n";

/// Carpeta nueva para cada test.
fn scratch() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let name = format!(
        "lcp-system-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    std::env::temp_dir().join(name)
}

fn put(path: &Path) {
    fs::create_dir_all(path.parent().expect("carpeta")).expect("crear");
    fs::write(path, "logotipo").expect("escribir");
}

#[test]
fn the_name_and_the_logo_come_from_os_release() {
    let data = scratch();
    let logo = data.join("pixmaps/archlinux-logo.svg");
    put(&logo);
    let system = describe(
        ARCH,
        Some("6.12.4-arch1-1".to_string()),
        std::slice::from_ref(&data),
    );
    assert_eq!(system.name, "Arch Linux");
    assert_eq!(system.kernel.as_deref(), Some("6.12.4-arch1-1"));
    assert_eq!(system.logo, Some(logo));
    assert!(
        system.logo_is_drawing(),
        "un .svg se puede pintar de un color"
    );
    fs::remove_dir_all(data).expect("limpiar");
}

#[test]
fn without_a_named_logo_the_usual_names_are_tried() {
    let data = scratch();
    let by_id = data.join("icons/hicolor/scalable/apps/distributor-logo-miso.svg");
    put(&by_id);
    let system = describe("NAME=Miso\nID=miso\n", None, std::slice::from_ref(&data));
    assert_eq!((system.name.as_str(), system.logo), ("Miso", Some(by_id)));

    let picture = data.join("pixmaps/sopa-logo.png");
    put(&picture);
    let system = describe("ID=sopa\n", None, std::slice::from_ref(&data));
    assert_eq!(system.logo, Some(picture));
    assert!(!system.logo_is_drawing(), "una foto se enseña tal cual");
    fs::remove_dir_all(data).expect("limpiar");
}

#[test]
fn a_system_that_says_nothing_is_just_linux() {
    let system = describe("", None, &[scratch()]);
    assert_eq!(
        system,
        System {
            name: "Linux".to_string(),
            kernel: None,
            logo: None
        }
    );
    // Dice qué logotipo tiene, pero el archivo no está.
    assert_eq!(describe(ARCH, None, &[scratch()]).logo, None);
}

#[test]
fn values_lose_their_quotes_and_their_escapes() {
    let text = "# comentario\nNAME='Mi sistema'\n  ID = raro\nVERSION=\"1.0 \\\"beta\\\"\"\nEMPTY=\"\"\nPLAIN=tal-cual\n";
    assert_eq!(value_of(text, "NAME").as_deref(), Some("Mi sistema"));
    assert_eq!(value_of(text, "VERSION").as_deref(), Some("1.0 \"beta\""));
    assert_eq!(value_of(text, "PLAIN").as_deref(), Some("tal-cual"));
    assert_eq!(value_of(text, "EMPTY"), None, "vacío es como no estar");
    assert_eq!(value_of(text, "ID"), None, "la clave va pegada al igual");
    assert_eq!(value_of(text, "NO_ESTA"), None);
}

#[test]
fn this_machine_tells_who_it_is() {
    let system = read();
    assert!(!system.name.is_empty());
    assert!(system.kernel.is_some(), "en Linux siempre hay núcleo");
}
