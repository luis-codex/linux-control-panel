//! Las miniaturas de las ventanas, para `linux-control-panel status`.

use std::time::Instant;

use linux_control_panel::domain::previews;
use linux_control_panel::ui::shell::{Services, State};

/// Pide la imagen de cada ventana, como al abrir la vista de los espacios, y cuenta cuántas
/// llegaron y cómo. No guarda ni enseña ninguna.
pub(super) fn pictures(services: &Services, state: &State) -> String {
    let wanted = previews::wanted(&state.workspaces, previews::DENSITY);
    if wanted.is_empty() {
        return "no hay ventanas con nombre que retratar".to_string();
    }
    let started = Instant::now();
    let shots = match services.previews.capture(&wanted) {
        Ok(shots) => shots,
        Err(error) => return format!("no: {error}"),
    };
    let took = started.elapsed().as_millis();
    let spaces = &state.workspaces;
    let hidden = spaces
        .list()
        .iter()
        .filter(|space| !spaces.is_active(space.id))
        .flat_map(|space| &space.windows)
        .filter(|window| shots.iter().any(|(id, _)| *id == window.id))
        .count();
    // Una imagen de un solo color es casi seguro una copia vacía.
    let flat = shots
        .iter()
        .filter(|(_, image)| {
            let first = image.pixels().next();
            image.pixels().all(|pixel| Some(pixel) == first)
        })
        .count();
    let largest = shots
        .iter()
        .map(|(_, image)| image.dimensions())
        .max_by_key(|(width, height)| width * height)
        .map_or(String::new(), |(width, height)| {
            format!("; la mayor, de {width} × {height} px")
        });
    format!(
        "{} de {} ventanas en {took} ms ({hidden} de espacios que no están en pantalla; de un \
         solo color, {flat}){largest}",
        shots.len(),
        wanted.len(),
    )
}
