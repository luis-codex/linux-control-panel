//! Reduce la imagen de una ventana sin tenerla nunca entera en memoria: a pantalla completa son
//! 8 MB por ventana, y el asignador tarda en devolver lo que una vez pidió.

use std::fs::File;
use std::io;
use std::os::unix::fs::FileExt as _;

use image::{Rgba, RgbaImage};

#[cfg(test)]
mod tests;

/// Filas del original que se leen de una vez.
const BAND: u32 = 64;

/// La imagen de `from` px que hay en `source`, reducida a `to` px promediando.
///
/// En `source` las filas van seguidas, y cada px como B, G, R, A con el color ya multiplicado
/// por el alfa: así las entrega Wayland. El resultado va en R, G, B, A y sin multiplicar: así lo
/// quiere quien pinta. `opaque`: el cuarto byte no es alfa y no se mira. `to` no pasa de
/// `from`: aquí no se agranda.
pub(super) fn shrink(
    source: &File,
    from: (u32, u32),
    to: (u32, u32),
    opaque: bool,
) -> io::Result<RgbaImage> {
    let (width, height) = from;
    if width == 0 || height == 0 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let to = (to.0.clamp(1, width), to.1.clamp(1, height));
    let line = width as usize * 4;
    // A qué columna del resultado va cada columna del original, y cuántas le tocan a cada una.
    let column: Vec<usize> = (0..u64::from(width))
        .map(|x| (x * u64::from(to.0) / u64::from(width)) as usize)
        .collect();
    let mut share = vec![0u64; to.0 as usize];
    for target in &column {
        share[*target] += 1;
    }
    let row_of = |y: u32| (u64::from(y) * u64::from(to.1) / u64::from(height)) as u32;
    let mut sums = vec![[0u64; 4]; to.0 as usize];
    let mut small = RgbaImage::new(to.0, to.1);
    let mut band = vec![0u8; BAND.min(height) as usize * line];
    // La fila del resultado que se está sumando y cuántas del original lleva.
    let (mut current, mut rows) = (0u32, 0u64);
    let mut start = 0;
    while start < height {
        let count = BAND.min(height - start);
        let bytes = &mut band[..count as usize * line];
        source.read_exact_at(bytes, u64::from(start) * line as u64)?;
        for (offset, row) in bytes.chunks_exact(line).enumerate() {
            let target = row_of(start + offset as u32);
            if target != current {
                settle(&mut small, current, &mut sums, &share, rows, opaque);
                (current, rows) = (target, 0);
            }
            for (pixel, target) in row.as_chunks::<4>().0.iter().zip(&column) {
                let sum = &mut sums[*target];
                sum[0] += u64::from(pixel[2]);
                sum[1] += u64::from(pixel[1]);
                sum[2] += u64::from(pixel[0]);
                sum[3] += u64::from(pixel[3]);
            }
            rows += 1;
        }
        start += count;
    }
    settle(&mut small, current, &mut sums, &share, rows, opaque);
    Ok(small)
}

/// Escribe la fila `row` del resultado con lo sumado de `rows` filas del original, y deja las
/// sumas a cero para la siguiente.
fn settle(
    small: &mut RgbaImage,
    row: u32,
    sums: &mut [[u64; 4]],
    share: &[u64],
    rows: u64,
    opaque: bool,
) {
    for (x, (sum, columns)) in sums.iter_mut().zip(share).enumerate() {
        let count = (columns * rows).max(1);
        let [red, green, blue, alpha] = sum.map(|total| (total + count / 2) / count);
        let pixel = if opaque {
            [red, green, blue, 255]
        } else if alpha == 0 {
            [0; 4]
        } else {
            let plain = |color: u64| (color * 255 / alpha).min(255);
            [plain(red), plain(green), plain(blue), alpha]
        };
        small.put_pixel(x as u32, row, Rgba(pixel.map(|value| value as u8)));
        *sum = [0; 4];
    }
}
