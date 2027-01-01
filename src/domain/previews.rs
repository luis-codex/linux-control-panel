//! Las imágenes de las ventanas, en pequeño: lo que la vista de los espacios enseña de cada una.

use std::collections::HashMap;
use std::sync::Arc;

use image::RgbaImage;

use super::shared::service::ServiceError;
use super::workspaces::Workspaces;

#[cfg(test)]
mod tests;

/// Px de imagen que se piden, como poco, por px lógico de pantalla. Una miniatura enseña la
/// pantalla a un décimo, más o menos: con un cuarto sobra en casi todas, y la imagen de una
/// ventana a pantalla completa no pasa de medio mega. Una pantalla estrecha de doble densidad
/// pinta las ventanas con más px que eso: ver [`density`].
pub const DENSITY: f32 = 0.25;
/// Y como mucho: un px de imagen por px lógico. Con más, cada imagen pesaría como su ventana.
const DENSEST: f32 = 1.0;

/// Los px de imagen por px lógico de pantalla que hay que pedir cuando la vista de los espacios
/// pinta las ventanas a `painted` px físicos por px lógico: esos mismos, para que la tarjeta
/// gráfica no tenga que agrandar la imagen, y nunca menos de [`DENSITY`].
pub fn density(painted: f32) -> f32 {
    if painted.is_finite() {
        painted.clamp(DENSITY, DENSEST)
    } else {
        DENSITY
    }
}

/// La imagen de una ventana que se pide: de cuál, y la caja, en px, en la que tiene que caber.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub id: String,
    pub fit: (u32, u32),
}

/// Lo que hay que pedir para enseñar `spaces`: la imagen de cada ventana que el escritorio sabe
/// nombrar, a `density` px por px lógico de pantalla (ver [`density`]).
pub fn wanted(spaces: &Workspaces, density: f32) -> Vec<Wanted> {
    // Al px entero de arriba: es lo más que ocupa la ventana al pintarla, con sus bordes ya en
    // px enteros.
    let side = |length: f32| (length * density).ceil().max(1.0) as u32;
    spaces
        .list()
        .iter()
        .flat_map(|space| &space.windows)
        .filter(|window| !window.id.is_empty())
        .map(|window| Wanted {
            id: window.id.clone(),
            fit: (side(window.rect.width), side(window.rect.height)),
        })
        .collect()
}

/// El tamaño al que se reduce una imagen de `from` px para caber en `fit` sin deformarse. Nunca
/// se agranda: lo que el compositor entrega ya es lo más nítido que hay. El lado que no llena la
/// caja se redondea hacia arriba, sin salirse de ella: mejor un px de más que uno de menos, que
/// habría que inventar al pintarla.
pub fn fitted(from: (u32, u32), fit: (u32, u32)) -> (u32, u32) {
    let ratio = |fit: u32, from: u32| f64::from(fit.max(1)) / f64::from(from.max(1));
    let scale = ratio(fit.0, from.0).min(ratio(fit.1, from.1)).min(1.0);
    let side = |length: u32, most: u32| {
        ((f64::from(length) * scale).ceil() as u32).clamp(1, length.min(most).max(1))
    };
    (side(from.0, fit.0), side(from.1, fit.1))
}

pub trait PreviewsPort: Send + Sync {
    /// La imagen de cada ventana pedida, ya reducida, con los píxeles en R, G, B, A. Las que el
    /// escritorio no entrega no salen: de esas se sigue enseñando lo que hubiera. Puede tardar:
    /// se llama fuera del hilo de la interfaz.
    fn capture(&self, wanted: &[Wanted]) -> Result<Vec<(String, RgbaImage)>, ServiceError>;
}

/// La última imagen que se tiene de cada ventana.
#[derive(Clone, Default)]
pub struct Album {
    images: HashMap<String, Arc<RgbaImage>>,
}

impl Album {
    pub fn get(&self, id: &str) -> Option<&Arc<RgbaImage>> {
        self.images.get(id)
    }

    pub fn len(&self) -> usize {
        self.images.len()
    }

    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    /// Si `image` es la que se guarda de la ventana `id`.
    pub fn holds(&self, id: &str, image: &Arc<RgbaImage>) -> bool {
        self.get(id).is_some_and(|kept| Arc::ptr_eq(kept, image))
    }

    /// Guarda las imágenes recién hechas. La que salió igual que la que había no cuenta: quien
    /// la pinta no tiene que rehacer nada. Dice si cambió algo.
    pub fn keep(&mut self, shots: Vec<(String, RgbaImage)>) -> bool {
        let mut changed = false;
        for (id, image) in shots {
            if self.get(&id).is_some_and(|kept| **kept == image) {
                continue;
            }
            self.images.insert(id, Arc::new(image));
            changed = true;
        }
        changed
    }

    /// Tira las de las ventanas que ya no están en `spaces`. Dice si tiró alguna.
    pub fn retain(&mut self, spaces: &Workspaces) -> bool {
        let before = self.images.len();
        self.images.retain(|id, _| {
            spaces
                .list()
                .iter()
                .flat_map(|space| &space.windows)
                .any(|window| window.id == *id)
        });
        self.images.len() != before
    }
}
