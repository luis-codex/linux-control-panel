//! Lee un archivo `.desktop`, según la Desktop Entry Specification de freedesktop.org.

use super::AppEntry;

#[cfg(test)]
mod tests;

/// Qué idiomas y qué escritorio hay: de eso dependen el nombre y si la entrada se muestra.
#[derive(Clone, Copy, Debug)]
pub struct Reading<'a> {
    /// Idioma del sistema, con su país y su variante si los tiene y sin la codificación
    /// (`es`, `pt_BR`, `sr_RS@latin`): en él sale el nombre, si la entrada lo trae. Vacío: sin
    /// traducir.
    pub language: &'a str,
    /// Otros idiomas en los que también se puede buscar.
    pub also: &'a [&'a str],
    /// Nombres del escritorio actual, como en `XDG_CURRENT_DESKTOP`.
    pub desktops: &'a [&'a str],
}

/// Una clave del grupo `[Desktop Entry]`, con su idioma si lo lleva (`Name[es]`).
struct Field<'a> {
    key: &'a str,
    locale: Option<&'a str>,
    value: String,
}

/// La aplicación que describe `text`. `None` si no debe salir en el buscador: no es una
/// aplicación, está oculta, es de otro escritorio o no dice qué lanzar.
pub fn parse(id: &str, text: &str, reading: Reading<'_>) -> Option<AppEntry> {
    let fields = fields(text);
    let plain = |name: &str| {
        fields
            .iter()
            .find(|field| field.key == name && field.locale.is_none())
            .map(|field| field.value.as_str())
    };
    let flag = |name: &str| plain(name) == Some("true");
    if plain("Type") != Some("Application") || flag("NoDisplay") || flag("Hidden") {
        return None;
    }
    let here = |name: &str| {
        plain(name).map(|value| {
            value
                .split(';')
                .any(|desktop| reading.desktops.contains(&desktop))
        })
    };
    if here("OnlyShowIn") == Some(false) || here("NotShowIn") == Some(true) {
        return None;
    }
    let exec = plain("Exec")?;
    // El nombre que se enseña es el de la clave más precisa que valga para el sistema.
    let shown = |name: &str| {
        keys_for(reading.language).into_iter().find_map(|wanted| {
            fields
                .iter()
                .find(|field| {
                    field.key == name && field.locale.is_some_and(|locale| bare(locale) == wanted)
                })
                .map(|field| field.value.as_str())
        })
    };
    let name = shown("Name").unwrap_or(plain("Name")?).to_string();
    // Para buscarla vale más: cualquier nombre en uno de los idiomas, sea del país que sea.
    let languages: Vec<&str> = [reading.language]
        .into_iter()
        .chain(reading.also.iter().copied())
        .map(language_of)
        .filter(|language| !language.is_empty())
        .collect();
    let mut aliases: Vec<String> = Vec::new();
    for key in ["Name", "GenericName", "Keywords"] {
        let translated = fields
            .iter()
            .filter(|field| {
                field.key == key
                    && field
                        .locale
                        .is_some_and(|locale| languages.contains(&language_of(locale)))
            })
            .map(|field| field.value.as_str());
        for value in plain(key).into_iter().chain(translated) {
            for alias in value.split(';').map(str::trim) {
                if !alias.is_empty() && alias != name && !aliases.iter().any(|known| known == alias)
                {
                    aliases.push(alias.to_string());
                }
            }
        }
    }
    let text_of = |name: &str| {
        plain(name)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };
    let icon = text_of("Icon");
    let command = split_exec(exec, &name, icon.as_deref());
    if command.is_empty() {
        return None;
    }
    Some(AppEntry {
        id: id.to_string(),
        name,
        aliases,
        command,
        icon,
        icon_path: None,
        terminal: flag("Terminal"),
        window_class: text_of("StartupWMClass"),
    })
}

/// Las claves del grupo `[Desktop Entry]`. Los grupos que siguen son acciones y no cuentan.
fn fields(text: &str) -> Vec<Field<'_>> {
    let mut fields = Vec::new();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            if inside {
                break;
            }
            inside = line == "[Desktop Entry]";
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if !inside {
            continue;
        }
        let (key, locale) = match key.trim().split_once('[') {
            None => (key.trim(), None),
            Some((key, rest)) => match rest.strip_suffix(']') {
                Some(locale) => (key, Some(locale)),
                None => continue,
            },
        };
        fields.push(Field {
            key,
            locale,
            value: unescape(value.trim()),
        });
    }
    fields
}

/// El idioma de una configuración regional: el de `es_ES` es `es`, que no es `eo`.
fn language_of(locale: &str) -> &str {
    locale.split(['_', '@', '.']).next().unwrap_or_default()
}

/// Una configuración regional sin su codificación: `sr_RS.UTF-8@latin` → `sr_RS@latin`.
fn bare(locale: &str) -> String {
    let (place, variant) = match locale.split_once('@') {
        Some((place, variant)) => (place, Some(variant)),
        None => (locale, None),
    };
    let place = place.split('.').next().unwrap_or_default();
    match variant {
        Some(variant) => format!("{place}@{variant}"),
        None => place.to_string(),
    }
}

/// Las claves que valen para un sistema en `locale`, de la más precisa a la más general, en el
/// orden que manda la especificación: `lang_PAÍS@VARIANTE`, `lang_PAÍS`, `lang@VARIANTE` y
/// `lang`. El nombre de otro país no vale: `Name[en_GB]` no es el de un sistema `en_US`.
fn keys_for(locale: &str) -> Vec<String> {
    let locale = bare(locale);
    let (place, variant) = match locale.split_once('@') {
        Some((place, variant)) => (place, Some(variant)),
        None => (locale.as_str(), None),
    };
    let (language, country) = match place.split_once('_') {
        Some((language, country)) => (language, Some(country)),
        None => (place, None),
    };
    if language.is_empty() {
        return Vec::new();
    }
    let mut keys = Vec::new();
    if let (Some(country), Some(variant)) = (country, variant) {
        keys.push(format!("{language}_{country}@{variant}"));
    }
    if let Some(country) = country {
        keys.push(format!("{language}_{country}"));
    }
    if let Some(variant) = variant {
        keys.push(format!("{language}@{variant}"));
    }
    keys.push(language.to_string());
    keys
}

/// Deshace los escapes de un valor de texto: `\s`, `\n`, `\t`, `\r` y `\\`.
fn unescape(value: &str) -> String {
    if !value.contains('\\') {
        return value.to_string();
    }
    let mut plain = String::with_capacity(value.len());
    let mut letters = value.chars();
    while let Some(letter) = letters.next() {
        if letter != '\\' {
            plain.push(letter);
            continue;
        }
        match letters.next() {
            Some('s') => plain.push(' '),
            Some('n') => plain.push('\n'),
            Some('t') => plain.push('\t'),
            Some('r') => plain.push('\r'),
            Some('\\') => plain.push('\\'),
            Some(other) => plain.extend(['\\', other]),
            None => plain.push('\\'),
        }
    }
    plain
}

/// Parte la clave `Exec` en programa y argumentos, como la lee GLib: igual que el shell.
///
/// Unas comillas, dobles o simples, hacen un solo argumento de lo que encierran. Fuera de ellas
/// una barra invertida protege a la letra que la sigue (`Mi\ carpeta`), y dentro de las dobles
/// solo a las cuatro que ahí significan algo.
///
/// De los códigos de campo, `%c` es el nombre de la aplicación e `%i` su icono, como
/// `--icon ICONO`. Los demás (`%f`, `%U`…) son los archivos que abrir: el buscador abre la
/// aplicación sin ninguno, así que se quitan.
fn split_exec(exec: &str, name: &str, icon: Option<&str>) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    // Distingue un argumento vacío (`""`) de no haber empezado ninguno.
    let mut started = false;
    // La comilla que está abierta, si hay alguna.
    let mut quote: Option<char> = None;
    let mut letters = exec.chars().peekable();
    while let Some(letter) = letters.next() {
        match (quote, letter) {
            (Some(open), close) if open == close => quote = None,
            (Some('"'), '\\') => match letters.peek() {
                Some('"' | '`' | '$' | '\\') => word.extend(letters.next()),
                _ => word.push('\\'),
            },
            // Entre comillas simples no hay nada que proteger: todo vale por lo que es.
            (Some(_), other) => word.push(other),
            (None, '"' | '\'') => {
                quote = Some(letter);
                started = true;
            }
            (None, '\\') => {
                // Si es la última letra no protege a ninguna, y se queda.
                word.push(letters.next().unwrap_or('\\'));
                started = true;
            }
            (None, ' ' | '\t') => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            (None, '%') => match letters.next() {
                Some('%') => {
                    word.push('%');
                    started = true;
                }
                Some('c') => {
                    word.push_str(name);
                    started = true;
                }
                Some('i') => {
                    if let Some(icon) = icon {
                        // Son dos argumentos: lo que hubiera a medias se acaba antes.
                        if started {
                            words.push(std::mem::take(&mut word));
                            started = false;
                        }
                        words.extend(["--icon".to_string(), icon.to_string()]);
                    }
                }
                _ => {}
            },
            (None, other) => {
                word.push(other);
                started = true;
            }
        }
    }
    if started {
        words.push(word);
    }
    words
}
