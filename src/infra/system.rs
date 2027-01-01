//! Quién es el sistema operativo, según `os-release`, y dónde guarda su logotipo.

use std::fs;
use std::path::PathBuf;

use crate::domain::system::System;
use crate::infra::shared::icons;

#[cfg(test)]
mod tests;

/// Dónde está `os-release`: el del administrador y, si no, el de fábrica.
const OS_RELEASE: [&str; 2] = ["/etc/os-release", "/usr/lib/os-release"];
const KERNEL_RELEASE: &str = "/proc/sys/kernel/osrelease";
const FALLBACK_NAME: &str = "Linux";

/// Lee quién es el sistema. No falla: lo que no se sepa se queda sin enseñar.
pub fn read() -> System {
    let os_release = OS_RELEASE
        .iter()
        .find_map(|path| fs::read_to_string(path).ok())
        .unwrap_or_default();
    let kernel = fs::read_to_string(KERNEL_RELEASE)
        .ok()
        .map(|release| release.trim().to_string())
        .filter(|release| !release.is_empty());
    describe(&os_release, kernel, &icons::data_dirs())
}

fn describe(os_release: &str, kernel: Option<String>, data_dirs: &[PathBuf]) -> System {
    let field = |key: &str| value_of(os_release, key);
    let id = field("ID");
    // El icono que nombra el sistema y, si no nombra ninguno, los que se usan por costumbre. No
    // se busca en el tema del usuario: ahí los logotipos van dentro de un marco de color.
    let names = [
        field("LOGO"),
        id.as_ref().map(|id| format!("{id}-logo")),
        id.as_ref().map(|id| format!("distributor-logo-{id}")),
    ];
    System {
        name: field("NAME").unwrap_or_else(|| FALLBACK_NAME.to_string()),
        kernel,
        logo: names
            .into_iter()
            .flatten()
            .find_map(|name| icons::find(&name, data_dirs, None)),
    }
}

/// El valor de `key` en un `os-release`: líneas `CLAVE=valor`, con comillas o sin ellas.
fn value_of(os_release: &str, key: &str) -> Option<String> {
    os_release
        .lines()
        .find_map(|line| {
            let (name, value) = line.trim().split_once('=')?;
            (name == key).then(|| unquoted(value.trim()))
        })
        .filter(|value| !value.is_empty())
}

/// Quita las comillas de un valor y las barras que protegen caracteres dentro de ellas.
fn unquoted(value: &str) -> String {
    let inside = ['"', '\''].into_iter().find_map(|quote| {
        value
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote))
    });
    let Some(inside) = inside else {
        return value.to_string();
    };
    let mut text = String::with_capacity(inside.len());
    let mut letters = inside.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => text.extend(letters.next()),
            letter => text.push(letter),
        }
    }
    text
}
