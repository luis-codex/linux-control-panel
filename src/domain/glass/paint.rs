//! Pinta una imagen punto a punto repartiendo sus filas entre varios hilos. Cada punto se calcula
//! por su cuenta, así que sale lo mismo con un hilo que con ocho.
//!
//! Es lo que deja fabricar un cristal dentro de un fotograma: una pieza grande pasa de unos 15 ms
//! a un par, y una pantalla de 100 Hz pide un fotograma cada 10.

use std::num::NonZero;
use std::sync::OnceLock;
use std::thread;

use image::{Rgba, RgbaImage};

/// Lo más que se reparte una imagen: con más hilos se gana poco y se estorba al resto.
const MOST_WORKERS: usize = 8;
/// Puntos por debajo de los cuales arrancar otro hilo cuesta más de lo que ahorra.
const WORTH_A_WORKER: usize = 4096;

/// Los hilos entre los que se reparte una imagen de `points` puntos.
fn workers(points: usize) -> usize {
    static CORES: OnceLock<usize> = OnceLock::new();
    let cores = *CORES.get_or_init(|| thread::available_parallelism().map_or(1, NonZero::get));
    cores.min(MOST_WORKERS).min(points / WORTH_A_WORKER).max(1)
}

/// La imagen de `width` × `height` en la que cada punto es lo que diga `pixel` de su columna y su
/// fila.
pub fn image(width: u32, height: u32, pixel: impl Fn(u32, u32) -> Rgba<u8> + Sync) -> RgbaImage {
    let (columns, rows) = (width as usize, height as usize);
    if columns == 0 || rows == 0 {
        return RgbaImage::new(width, height);
    }
    let row_bytes = columns * 4;
    let mut raw = vec![0_u8; row_bytes * rows];
    let workers = workers(columns * rows).min(rows);
    let band_rows = rows.div_ceil(workers);
    let fill = |first_row: usize, band: &mut [u8]| {
        for (offset, row) in band.chunks_exact_mut(row_bytes).enumerate() {
            let y = (first_row + offset) as u32;
            for (x, out) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                *out = pixel(x as u32, y).0;
            }
        }
    };
    thread::scope(|scope| {
        let fill = &fill;
        let mut bands = raw.chunks_mut(band_rows * row_bytes).enumerate();
        // La primera franja la pinta este hilo: con una sola no se arranca ninguno.
        let own = bands.next();
        for (index, band) in bands {
            scope.spawn(move || fill(index * band_rows, band));
        }
        if let Some((_, band)) = own {
            fill(0, band);
        }
    });
    // El búfer mide justo ancho × alto × 4, que es lo único que `from_raw` comprueba.
    RgbaImage::from_raw(width, height, raw).unwrap_or_else(|| RgbaImage::new(width, height))
}
