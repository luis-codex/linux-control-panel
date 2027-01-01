//! Avisar al usuario por el servicio de notificaciones del escritorio, como cualquier programa.

use std::path::Path;

use super::process;

const PROGRAM: &str = "notify-send";

/// Manda un aviso en nombre de `app`, con `picture` como su imagen si se da.
pub fn send(app: &str, summary: &str, body: &str, picture: Option<&Path>) {
    // La imagen va como la del aviso, no como el icono de quien lo manda.
    let picture = picture.map(|path| format!("string:image-path:{}", path.display()));
    let mut args = vec!["--app-name", app];
    if let Some(picture) = &picture {
        args.extend(["--hint", picture]);
    }
    args.extend(["--", summary, body]);
    // Lo que se avisa ya está hecho: si el aviso no sale, basta con dejar dicho por qué.
    if let Err(error) = process::run(PROGRAM, &args) {
        eprintln!("linux-control-panel: no se pudo avisar: {error}");
    }
}
