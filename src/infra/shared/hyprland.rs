//! Lo que comparten los adaptadores que hablan con Hyprland: su socket de eventos.

use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::thread;

use crate::domain::shared::service::{Changed, ServiceError, Watch};
use crate::infra::shared::lines;

/// El socket por el que Hyprland cuenta lo que pasa.
fn events_socket() -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
    let instance = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    Some(
        PathBuf::from(runtime)
            .join("hypr")
            .join(instance)
            .join(".socket2.sock"),
    )
}

/// Avisa con `changed` cada vez que Hyprland cuenta un evento que `wanted` reconoce. Cada evento
/// es una línea, `nombre>>datos`. `thread` es el nombre del hilo que escucha.
pub fn follow_events(
    thread: &str,
    wanted: fn(&str) -> bool,
    changed: Changed,
) -> Result<Watch, ServiceError> {
    let path = events_socket().ok_or_else(|| ServiceError::Missing("Hyprland".to_string()))?;
    let failed = |error: std::io::Error| ServiceError::Failed {
        command: format!("conectar con {}", path.display()),
        detail: error.to_string(),
    };
    let stream = UnixStream::connect(&path).map_err(failed)?;
    let closer = stream.try_clone().map_err(failed)?;
    thread::Builder::new()
        .name(thread.to_string())
        .spawn(move || {
            // Por aquí pasan los títulos de las ventanas, y no todos son UTF-8.
            for line in lines::of(stream) {
                if wanted(&line) {
                    changed();
                }
            }
        })
        .map_err(failed)?;
    Ok(Watch::new(move || {
        // Cerrar el socket hace que el hilo termine su lectura. Si ya estaba cerrado, mejor.
        let _ = closer.shutdown(Shutdown::Both);
    }))
}
