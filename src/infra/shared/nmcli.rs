//! Lo que contesta `nmcli --terse`, que usan el Wi-Fi y la lista de redes.

#[cfg(test)]
mod tests;

/// Parte una línea de `nmcli --terse`: los campos van separados por `:`, y un `:` o una `\`
/// dentro de un campo llevan una `\` delante.
pub fn split_terse(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => fields
                .last_mut()
                .into_iter()
                .for_each(|field| field.extend(letters.next())),
            ':' => fields.push(String::new()),
            other => fields
                .last_mut()
                .into_iter()
                .for_each(|field| field.push(other)),
        }
    }
    fields
}
