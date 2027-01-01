//! Las imágenes de las ventanas en memoria: dibujos de mentira, siempre los mismos.

use std::sync::Mutex;

use image::{Rgba, RgbaImage};

use super::locked;
use crate::domain::previews::{PreviewsPort, Wanted};
use crate::domain::shared::service::ServiceError;

/// Papel y tinta de una ventana de mentira: una terminal, un documento, un editor y un panel.
const LOOKS: [([u8; 3], [u8; 3]); 4] = [
    ([0x1c, 0x1f, 0x26], [0x8f, 0xd6, 0xa4]),
    ([0xf4, 0xf2, 0xee], [0x3b, 0x3f, 0x4a]),
    ([0x23, 0x27, 0x3a], [0xa8, 0xb4, 0xe8]),
    ([0xe7, 0xec, 0xf3], [0x2f, 0x6f, 0xc4]),
];

#[derive(Default)]
pub struct MemoryPreviews {
    /// Las ventanas de las que no se entrega imagen.
    blind: Vec<String>,
    /// Lo que se pidió cada vez.
    asked: Mutex<Vec<Vec<Wanted>>>,
}

impl MemoryPreviews {
    /// Como un escritorio que no sabe retratar las ventanas `blind`.
    pub fn without(blind: &[&str]) -> Self {
        Self {
            blind: blind.iter().map(|id| id.to_string()).collect(),
            asked: Mutex::default(),
        }
    }

    /// Lo que se pidió cada vez, en orden.
    pub fn asked(&self) -> Vec<Vec<Wanted>> {
        locked(&self.asked).clone()
    }
}

impl PreviewsPort for MemoryPreviews {
    fn capture(&self, wanted: &[Wanted]) -> Result<Vec<(String, RgbaImage)>, ServiceError> {
        locked(&self.asked).push(wanted.to_vec());
        Ok(wanted
            .iter()
            .filter(|want| !self.blind.contains(&want.id))
            .map(|want| (want.id.clone(), picture(&want.id, want.fit)))
            .collect())
    }
}

/// Una ventana de mentira de `size` px: una franja de título y unos renglones. La misma ventana
/// sale siempre igual, y dos distintas casi nunca.
pub fn picture(id: &str, size: (u32, u32)) -> RgbaImage {
    let (width, height) = (size.0.max(1), size.1.max(1));
    let seed = id.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    let (paper, ink) = LOOKS[seed as usize % LOOKS.len()];
    let mixed = |amount: u32| {
        let channel = |index: usize| {
            ((u32::from(paper[index]) * (100 - amount) + u32::from(ink[index]) * amount) / 100)
                as u8
        };
        Rgba([channel(0), channel(1), channel(2), 255])
    };
    let (title, line, margin) = (
        (height / 9).max(2),
        (height / 14).max(1),
        (width / 12).max(1),
    );
    RgbaImage::from_fn(width, height, |x, y| {
        if y < title {
            return mixed(16);
        }
        // Un renglón sí y otro no, cada uno de un largo.
        let row = (y - title) / line;
        let cut = (seed >> ((row / 2) % 5 * 3)) & 7;
        let reach = width.saturating_sub(margin + cut * width / 14);
        if row % 2 == 1 && row / 2 < 6 && x >= margin && x < reach {
            mixed(38)
        } else {
            mixed(0)
        }
    })
}
