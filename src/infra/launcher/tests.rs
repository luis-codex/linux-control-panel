use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

/// Carpeta nueva para cada test.
fn scratch() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let name = format!(
        "lcp-apps-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    std::env::temp_dir().join(name)
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().expect("carpeta")).expect("crear");
    fs::write(path, text).expect("escribir");
}

fn entry(name: &str, extra: &str) -> String {
    format!("[Desktop Entry]\nType=Application\nName={name}\nExec=run-{name}\n{extra}")
}

#[test]
fn the_catalog_reads_every_data_folder_and_sorts_by_name() {
    let root = scratch();
    let (user, system) = (root.join("user"), root.join("system"));
    put(
        &system.join("applications/zeta.desktop"),
        &entry("Zeta", ""),
    );
    put(
        &system.join("applications/alfa.desktop"),
        &entry("alfa", ""),
    );
    put(
        &user.join("applications/kde/beta.desktop"),
        &entry("Beta", ""),
    );
    put(&user.join("applications/notas.txt"), "no es una entrada");
    let catalog = XdgApps::new(vec![user, system], "es", &["Hyprland"], Some("Tema"));
    let apps = catalog.apps().expect("leer");
    let listed: Vec<(&str, &str)> = apps
        .iter()
        .map(|app| (app.id.as_str(), app.name.as_str()))
        .collect();
    assert_eq!(
        listed,
        [("alfa", "alfa"), ("kde-beta", "Beta"), ("zeta", "Zeta")],
        "el id de una subcarpeta lleva su nombre delante"
    );
    fs::remove_dir_all(root).expect("limpiar");
}

#[test]
fn the_users_folder_overrides_the_systems_even_to_hide_an_app() {
    let root = scratch();
    let (user, system) = (root.join("user"), root.join("system"));
    put(&system.join("applications/uno.desktop"), &entry("Uno", ""));
    put(&system.join("applications/dos.desktop"), &entry("Dos", ""));
    put(
        &user.join("applications/uno.desktop"),
        &entry("Uno mío", ""),
    );
    put(
        &user.join("applications/dos.desktop"),
        &entry("Dos", "Hidden=true\n"),
    );
    let catalog = XdgApps::new(vec![user, system], "es", &["Hyprland"], Some("Tema"));
    let names: Vec<String> = catalog
        .apps()
        .expect("leer")
        .into_iter()
        .map(|app| app.name)
        .collect();
    assert_eq!(names, ["Uno mío"]);
    fs::remove_dir_all(root).expect("limpiar");
}

#[test]
fn the_language_keeps_its_country_and_loses_its_encoding() {
    assert_eq!(language_of("es_ES.UTF-8"), "es_ES");
    assert_eq!(language_of("en_US.UTF-8"), "en_US");
    assert_eq!(language_of("es"), "es");
    assert_eq!(language_of("ca@valencia"), "ca@valencia");
    assert_eq!(language_of("sr_RS.UTF-8@latin"), "sr_RS@latin");
    assert_eq!(language_of("C"), "");
    assert_eq!(language_of("C.UTF-8"), "");
    assert_eq!(language_of("POSIX"), "");
    assert_eq!(language_of(""), "");
}

#[test]
fn every_app_comes_with_the_file_of_its_icon() {
    let data = scratch();
    put(&data.join("icons/Tema/apps/scalable/uno.svg"), "icono");
    put(
        &data.join("applications/uno.desktop"),
        &entry("Uno", "Icon=uno\n"),
    );
    let catalog = XdgApps::new(vec![data.clone()], "es", &["Hyprland"], Some("Tema"));
    let apps = catalog.apps().expect("leer");
    assert_eq!(
        apps[0].icon_path,
        Some(data.join("icons/Tema/apps/scalable/uno.svg"))
    );
    fs::remove_dir_all(data).expect("limpiar");
}

/// Lo que dice la especificación: con el sistema en `lang_PAÍS` se mira `Name[lang_PAÍS]` y luego
/// `Name[lang]`; el nombre de otro país (`Name[en_GB]` para `en_US`) no vale.
#[test]
fn the_name_shown_is_the_one_of_the_users_country() {
    let data = scratch();
    put(
        &data.join("applications/archivos.desktop"),
        &entry("Files", "Name[pt]=Ficheiros\nName[pt_BR]=Arquivos\n"),
    );
    put(
        &data.join("applications/color.desktop"),
        &entry("Color Picker", "Name[en_GB]=Colour Picker\n"),
    );
    // Como `XdgApps::from_env`, con el idioma que diga `LANG`.
    let names = |locale: &str| -> Vec<String> {
        XdgApps::new(
            vec![data.clone()],
            &language_of(locale),
            &["Hyprland"],
            Some("Tema"),
        )
        .apps()
        .expect("leer")
        .into_iter()
        .map(|app| app.name)
        .collect()
    };
    let shown = ["en_GB.UTF-8", "en_US.UTF-8", "pt_PT.UTF-8", "pt_BR.UTF-8"]
        .map(|locale| format!("{locale}: {}", names(locale).join(", ")));
    fs::remove_dir_all(data).expect("limpiar");
    assert_eq!(
        shown,
        [
            "en_GB.UTF-8: Colour Picker, Files",
            // El nombre británico no es el de un sistema en_US.
            "en_US.UTF-8: Color Picker, Files",
            "pt_PT.UTF-8: Color Picker, Ficheiros",
            // Con los dos en el archivo, el de Brasil antes que el de Portugal.
            "pt_BR.UTF-8: Arquivos, Color Picker",
        ]
    );
}

/// `%c` no es un archivo que abrir: la especificación manda cambiarlo por el nombre traducido
/// de la aplicación, no quitarlo.
#[test]
fn the_field_code_for_the_name_becomes_the_name() {
    let data = scratch();
    put(
        &data.join("applications/visor.desktop"),
        "[Desktop Entry]\nType=Application\nName=Viewer\nName[es]=Visor\n\
         Exec=visor --caption %c %U\n",
    );
    let catalog = XdgApps::new(vec![data.clone()], "es", &["Hyprland"], Some("Tema"));
    let apps = catalog.apps().expect("leer");
    fs::remove_dir_all(data).expect("limpiar");
    assert_eq!(apps[0].command, ["visor", "--caption", "Visor"]);
}

/// Hasta mediados de 2025 Wine escribía así sus entradas: sin comillas, con una barra invertida
/// delante de cada espacio. La especificación no lo contempla, pero GLib y los demás lanzadores
/// lo leen como el shell, y esos archivos siguen en `~/.local/share/applications/wine`.
#[test]
fn a_command_escaped_the_way_the_shell_reads_it_keeps_its_arguments() {
    let data = scratch();
    put(
        &data.join("applications/wine/bloc.desktop"),
        concat!(
            "[Desktop Entry]\nType=Application\nName=Bloc de notas\n",
            r#"Exec=env WINEPREFIX="/home/ana/.wine" wine "#,
            r"C:\\\\ProgramData\\\\Start\\ Menu\\\\Programs\\\\Bloc\\ de\\ notas.lnk",
            "\n",
        ),
    );
    let catalog = XdgApps::new(vec![data.clone()], "es", &["Hyprland"], Some("Tema"));
    let apps = catalog.apps().expect("leer");
    fs::remove_dir_all(data).expect("limpiar");
    assert_eq!(
        apps[0].command,
        [
            "env",
            "WINEPREFIX=/home/ana/.wine",
            "wine",
            r"C:\ProgramData\Start Menu\Programs\Bloc de notas.lnk",
        ]
    );
}
