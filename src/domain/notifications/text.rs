//! El texto de un aviso, listo para enseñarlo.

/// Las entidades que la especificación deja usar en el cuerpo de un aviso.
const ENTITIES: [(&str, char); 5] = [
    ("&amp;", '&'),
    ("&lt;", '<'),
    ("&gt;", '>'),
    ("&quot;", '"'),
    ("&apos;", '\''),
];

/// Las marcas de la especificación que van solas, sin nada detrás del nombre, y el salto de
/// línea que muchas aplicaciones mandan con ellas.
const BARE: [&str; 4] = ["b", "i", "u", "br"];
/// Las que llevan atributos: un enlace y una imagen.
const WITH_ATTRIBUTES: [&str; 2] = ["a", "img"];

/// Lo más que se lee de un texto, en bytes. Lo que pase de ahí no se iba a enseñar, y un aviso
/// lo puede mandar cualquier programa de la sesión con el tamaño que quiera.
const READ: usize = 16 * 1024;

/// El texto sin las marcas con las que algunas aplicaciones lo adornan (`<b>`, `<a href>`…) y con
/// sus entidades leídas (`&amp;`). Queda en un solo párrafo, sin espacios de más. Lo que va entre
/// «<» y «>» y no es una de esas marcas es texto: una dirección de correo, el nombre de una tecla.
///
/// Cada tramo se recorre una vez: lo que tarda crece con el tamaño del texto y no más.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(['<', '&']) {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        if let Some(after) = tail.strip_prefix('<') {
            // Hasta lo primero que cierre o que abra otra vez: una marca no lleva otro «<» dentro.
            let closing = after
                .find(['<', '>'])
                .filter(|end| after[*end..].starts_with('>'));
            match closing.and_then(|end| Some((end, tag(&after[..end])?))) {
                Some((end, name)) => {
                    if name == "br" {
                        out.push(' ');
                    }
                    rest = &after[end + 1..];
                }
                // Un «<» suelto es texto.
                None => {
                    out.push('<');
                    rest = after;
                }
            }
        } else {
            match ENTITIES.iter().find(|(name, _)| tail.starts_with(name)) {
                Some((name, letter)) => {
                    out.push(*letter);
                    rest = &tail[name.len()..];
                }
                None => {
                    out.push('&');
                    rest = &tail[1..];
                }
            }
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Qué marca es lo que va entre «<» y «>», si es una de las de la especificación y no un texto
/// como «3 < 4 > 2» o «<ana@example.com>».
fn tag(inner: &str) -> Option<&'static str> {
    let inner = inner.strip_prefix('/').unwrap_or(inner);
    let end = inner
        .find(|letter: char| letter.is_ascii_whitespace() || letter == '/')
        .unwrap_or(inner.len());
    let (name, after) = inner.split_at(end);
    let known = |names: &[&'static str]| {
        names
            .iter()
            .copied()
            .find(|known| name.eq_ignore_ascii_case(known))
    };
    // Tras el nombre, a lo sumo el «/» de una marca que se cierra sola.
    let alone = after.trim_matches(|letter: char| letter.is_ascii_whitespace() || letter == '/');
    if alone.is_empty() {
        known(&BARE).or_else(|| known(&WITH_ATTRIBUTES))
    } else if after.contains('=') {
        known(&WITH_ATTRIBUTES)
    } else {
        None
    }
}

/// Lo mismo que [`plain`], sin pasar de `most` letras: lo que sobra se cambia por «…».
pub fn brief(text: &str, most: usize) -> String {
    clipped(&plain(&text[..text.floor_char_boundary(READ)]), most)
}

/// `text` sin pasar de `most` letras: lo que sobra se cambia por «…».
pub fn clipped(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some(_) => {
            let kept = most.saturating_sub(1);
            let end = text.char_indices().nth(kept).map_or(0, |(at, _)| at);
            format!("{}…", text[..end].trim_end())
        }
        None => text.to_string(),
    }
}
