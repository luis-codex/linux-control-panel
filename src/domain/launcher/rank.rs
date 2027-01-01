//! Qué tan bien responde una aplicación a lo que se ha escrito.

use super::AppEntry;

#[cfg(test)]
mod tests;

/// En minúsculas y sin acentos: así «musica» encuentra «Música».
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|letter| match letter {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

/// Puntos de `app` para `query`, que ya viene plegada con [`fold`]. `None`: no tiene que ver.
///
/// Manda dónde aparece lo escrito: el nombre antes que los otros nombres, y el principio antes
/// que el medio. A igualdad, gana el nombre más corto.
pub fn score(query: &str, app: &AppEntry) -> Option<u32> {
    if query.is_empty() {
        return None;
    }
    let name = fold(&app.name);
    let in_name = place(&name, query).map(|place| 6 + place);
    let in_alias = app
        .aliases
        .iter()
        .filter_map(|alias| place(&fold(alias), query))
        .max()
        .map(|place| 1 + place);
    let program = app
        .command
        .first()
        .map(|program| fold(program.rsplit('/').next().unwrap_or(program)));
    let in_program = program
        .is_some_and(|program| program.starts_with(query))
        .then_some(4);
    let scattered = follows(&name, query).then_some(1);
    let tier = [in_name, in_alias, in_program, scattered]
        .into_iter()
        .flatten()
        .max()?;
    let brevity = 99 - name.chars().count().min(99) as u32;
    Some(tier * 100 + brevity)
}

/// Dónde aparece `query` en `text`: 4 si es todo el texto, 3 si lo empieza, 2 si empieza una
/// de sus palabras y 1 si está en medio.
fn place(text: &str, query: &str) -> Option<u32> {
    if text == query {
        Some(4)
    } else if text.starts_with(query) {
        Some(3)
    } else if text
        .split(|letter: char| !letter.is_alphanumeric())
        .any(|word| word.starts_with(query))
    {
        Some(2)
    } else if text.contains(query) {
        Some(1)
    } else {
        None
    }
}

/// Las letras de `query` salen en `text` en ese orden, aunque no seguidas («ffx» en «firefox»).
fn follows(text: &str, query: &str) -> bool {
    let mut letters = text.chars();
    query
        .chars()
        .all(|wanted| letters.any(|letter| letter == wanted))
}
