//! El sistema operativo: cómo se llama y cuál es su logotipo.

use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct System {
    /// Nombre para enseñar, como «Arch Linux».
    pub name: String,
    /// Versión del núcleo, como «6.12.4-arch1-1». `None`: no se pudo leer.
    pub kernel: Option<String>,
    /// Archivo con el logotipo. `None`: el sistema no trae ninguno.
    pub logo: Option<PathBuf>,
}

impl System {
    /// Si el logotipo es un dibujo vectorial: se puede pintar de un solo color, como el de la
    /// barra de macOS. Una foto se enseña tal cual.
    pub fn logo_is_drawing(&self) -> bool {
        self.logo
            .as_deref()
            .and_then(|logo| logo.extension())
            .is_some_and(|kind| kind.eq_ignore_ascii_case("svg"))
    }
}
