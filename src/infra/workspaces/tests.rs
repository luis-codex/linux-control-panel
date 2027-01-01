use std::io::Write;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use super::*;

const SPACES: &str = r#"[
    {"id": 2, "name": "2", "windows": 1},
    {"name": "special:magic", "windows": 1},
    {"id": -98, "name": "special:viejo", "windows": 0},
    {"id": 1, "name": "1", "windows": 3}
]"#;
const ACTIVE: &str = r#"{"id": 2, "name": "2", "windows": 1}"#;
const CLIENTS: &str = r#"[
    {"class": "terminal", "at": [12, 46], "size": [942, 1022], "workspace": {"id": 1, "name": "1"},
     "mapped": true, "hidden": false, "floating": false, "focusHistoryID": 2},
    {"class": "visor", "at": [400, 300], "size": [640, 480], "workspace": {"id": 1, "name": "1"},
     "mapped": true, "hidden": false, "floating": true, "focusHistoryID": 3},
    {"class": "archivos", "at": [966, 46], "size": [942, 1022], "workspace": {"id": 1, "name": "1"},
     "mapped": true, "hidden": false, "floating": false, "focusHistoryID": 1},
    {"class": "navegador", "at": [12, 46], "size": [1896, 1022], "workspace": {"id": 2, "name": "2"},
     "mapped": true, "hidden": false, "floating": false, "focusHistoryID": 0},
    {"class": "oculta", "at": [0, 0], "size": [10, 10], "workspace": {"id": 2, "name": "2"},
     "mapped": true, "hidden": true, "floating": false, "focusHistoryID": 5},
    {"class": "musica", "at": [100, 100], "size": [800, 600], "workspace": {"name": "special:magic"},
     "mapped": true, "hidden": false, "floating": false, "focusHistoryID": 4}
]"#;

fn classes(space: &Workspace) -> Vec<&str> {
    space
        .windows
        .iter()
        .map(|window| window.class.as_str())
        .collect()
}

#[test]
fn only_the_numbered_spaces_come_out_in_order_with_the_one_on_screen() {
    let spaces = parse(SPACES, ACTIVE, CLIENTS).expect("es el JSON de hyprctl");
    let ids: Vec<u32> = spaces.list().iter().map(|space| space.id).collect();
    assert_eq!(ids, [1, 2], "los especiales no son espacios a los que ir");
    assert_eq!(spaces.active(), Some(2));
}

#[test]
fn each_space_gets_its_visible_windows_from_back_to_front() {
    let spaces = parse(SPACES, ACTIVE, CLIENTS).expect("es el JSON de hyprctl");
    // Las de mosaico primero, la más reciente encima; la flotante, encima de todas.
    assert_eq!(
        classes(&spaces.list()[0]),
        ["terminal", "archivos", "visor"]
    );
    assert_eq!(classes(&spaces.list()[1]), ["navegador"], "la oculta no");
    let terminal = &spaces.list()[0].windows[0];
    assert_eq!(
        terminal.rect,
        Rect {
            x: 12.0,
            y: 46.0,
            width: 942.0,
            height: 1022.0
        }
    );
}

#[test]
fn an_answer_that_is_not_the_expected_json_is_not_guessed() {
    assert_eq!(parse("Couldn't connect", ACTIVE, CLIENTS), None);
    assert_eq!(parse(SPACES, "{", CLIENTS), None);
    assert_eq!(parse(SPACES, ACTIVE, r#"[{"class": "sin sitio"}]"#), None);
    // Sin ventanas y sin espacio con número en pantalla también es una respuesta válida.
    let empty = parse("[]", "{}", "[]").expect("vacío es válido");
    assert!(empty.list().is_empty() && empty.active().is_none());
}

#[test]
fn going_to_a_space_is_asked_in_both_dialects_with_its_number_only() {
    assert_eq!(
        switch_command(Dialect::Classic, 3),
        ["dispatch", "workspace", "3"]
    );
    assert_eq!(
        switch_command(Dialect::Lua, 12),
        ["eval", "hl.dispatch(hl.dsp.focus({ workspace = 12 }))"]
    );
}

#[test]
fn the_events_that_matter_are_told_apart_from_the_rest() {
    let wanted = |event: &str| EVENTS.iter().any(|name| event.starts_with(name));
    assert!(wanted("workspace>>2") && wanted("openwindow>>80d0,2,terminal,Terminal"));
    assert!(!wanted("activewindow>>terminal,Terminal") && !wanted("workspacev2>>2,2"));
}

/// Con ese nombre se le pide al compositor la imagen de la ventana. Las versiones viejas de
/// Hyprland no lo dan: la ventana sale igual, sin nombre.
#[test]
fn each_window_carries_the_name_the_compositor_gives_it() {
    let clients = r#"[
        {"stableId": "18000001", "class": "terminal", "at": [0, 0], "size": [10, 10],
         "workspace": {"id": 1}, "focusHistoryID": 0},
        {"class": "vieja", "at": [0, 0], "size": [10, 10], "workspace": {"id": 1},
         "focusHistoryID": 1}
    ]"#;
    let spaces = parse(r#"[{"id": 1}]"#, r#"{"id": 1}"#, clients).expect("es el JSON de hyprctl");
    let ids: Vec<&str> = spaces.list()[0]
        .windows
        .iter()
        .map(|window| window.id.as_str())
        .collect();
    assert_eq!(ids, ["", "18000001"]);
}

/// La que está a pantalla completa tapa a todas, también a las flotantes; una maximizada no.
#[test]
fn a_full_screen_window_is_painted_over_the_floating_ones() {
    let clients = r#"[
        {"class": "flotante", "at": [0, 0], "size": [10, 10], "workspace": {"id": 1},
         "floating": true, "focusHistoryID": 0},
        {"class": "completa", "at": [0, 0], "size": [10, 10], "workspace": {"id": 1},
         "fullscreen": 2, "focusHistoryID": 3},
        {"class": "maximizada", "at": [0, 0], "size": [10, 10], "workspace": {"id": 1},
         "fullscreen": 1, "focusHistoryID": 5}
    ]"#;
    let spaces = parse(r#"[{"id": 1}]"#, r#"{"id": 1}"#, clients).expect("es el JSON de hyprctl");
    assert_eq!(
        classes(&spaces.list()[0]),
        ["maximizada", "flotante", "completa"]
    );
}

/// Mientras Hyprland siga en marcha, cada evento que interesa avisa. Por su socket pasan también
/// los títulos de las ventanas, y no todos son UTF-8: el de una aplicación X11 antigua llega en
/// Latin-1 tal cual. Una línea así no puede dejar sordo al que escucha.
#[test]
fn a_line_that_is_not_utf8_does_not_stop_the_watch() {
    const SOON: Duration = Duration::from_secs(5);
    const NAME: &str = "infra::workspaces::tests::a_line_that_is_not_utf8_does_not_stop_the_watch";
    const INSIDE: &str = "LCP_HYPRLAND_DE_MENTIRA";
    let Some(runtime) = std::env::var_os(INSIDE).map(PathBuf::from) else {
        // A Hyprland se le encuentra por el entorno. La prueba corre otra vez en un proceso
        // aparte, con el suyo: así no se lo cambia a las demás, que corren a la vez.
        let runtime = std::env::temp_dir().join(format!("lcp-h{}", std::process::id()));
        let again = Command::new(std::env::current_exe().expect("este binario de pruebas"))
            .args(["--exact", NAME, "--nocapture"])
            .env(INSIDE, &runtime)
            .env("XDG_RUNTIME_DIR", &runtime)
            .env("HYPRLAND_INSTANCE_SIGNATURE", "p")
            .output()
            .expect("lanzar la prueba");
        let _ = std::fs::remove_dir_all(runtime);
        let said = String::from_utf8_lossy(&again.stderr);
        assert!(again.status.success(), "{}", said.trim());
        return;
    };
    // Un Hyprland de mentira: solo su socket de eventos, en una carpeta de la prueba.
    let folder = runtime.join("hypr").join("p");
    std::fs::create_dir_all(&folder).expect("la carpeta del socket");
    let listener = UnixListener::bind(folder.join(".socket2.sock")).expect("el socket de eventos");
    let (sender, heard) = mpsc::channel();
    let watch = HyprlandWorkspaces::default()
        .watch(Arc::new(move || {
            let _ = sender.send(());
        }))
        .expect("vigilar los eventos");
    let (mut hyprland, _) = listener.accept().expect("la barra se conecta");

    hyprland.write_all(b"workspace>>1\n").expect("escribir");
    assert_eq!(
        heard.recv_timeout(SOON),
        Ok(()),
        "el primer cambio de espacio"
    );
    // «Sesión» en Latin-1: la ó es el byte F3, que suelto no es UTF-8.
    hyprland
        .write_all(b"activewindow>>visor,Sesi\xF3n\n")
        .expect("escribir");
    let later = hyprland.write_all(b"workspace>>2\n");
    assert_eq!(
        heard.recv_timeout(SOON),
        Ok(()),
        "el cambio de espacio que vino después del título raro (escribirlo dio {later:?})"
    );
    drop(watch);
}
