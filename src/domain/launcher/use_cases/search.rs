//! Buscar: de lo que se ha escrito a la lista de resultados.

mod command;
mod response;
#[cfg(test)]
mod tests;

pub use command::Command;
pub use response::Response;

use crate::domain::launcher::{AppEntry, Hit, calc, rank};

pub fn execute(command: Command, apps: &[AppEntry]) -> Response {
    let query = command.query.trim();
    if query.is_empty() || command.limit == 0 {
        return Response::default();
    }
    let folded = rank::fold(query);
    let mut found: Vec<(u32, &AppEntry)> = apps
        .iter()
        .filter_map(|app| Some((rank::score(&folded, app)?, app)))
        .collect();
    found.sort_by(|left, right| {
        right
            .0
            .cmp(&left.0)
            .then_with(|| left.1.name.cmp(&right.1.name))
    });
    // Si lo escrito es una cuenta, su resultado va el primero; con una sola fila, no cabe.
    let mut hits: Vec<Hit> = calc::answer(query)
        .filter(|_| command.limit > 1)
        .map(|result| Hit::Answer { result })
        .into_iter()
        .collect();
    let room = command.limit - 1 - hits.len();
    hits.extend(
        found
            .into_iter()
            .take(room)
            .map(|(_, app)| Hit::App(app.clone())),
    );
    hits.push(Hit::Web {
        query: query.to_string(),
    });
    Response { hits }
}
