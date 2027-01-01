//! Leer línea a línea lo que va escribiendo un programa o un socket.

use std::io::{BufRead, BufReader, Read};

#[cfg(test)]
mod tests;

/// Las líneas de `written`, hasta que se cierre o falle, sin su salto de línea.
///
/// Lo que no sea UTF-8 se lee como se pueda. Por aquí pasan títulos de ventanas y nombres que
/// pone otro programa, y uno en otra codificación no puede dejar sordo a quien escucha: dar la
/// lectura por acabada sería dejar de enterarse de todo lo que viene detrás.
pub fn of(written: impl Read) -> impl Iterator<Item = String> {
    BufReader::new(written)
        .split(b'\n')
        .map_while(Result::ok)
        .map(|line| {
            let line = String::from_utf8_lossy(&line);
            line.strip_suffix('\r').unwrap_or(&line).to_string()
        })
}
