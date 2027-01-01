//! Desenfoque barato: se reduce la imagen y se le pasan tres cajas, que se parecen a una gaussiana.

use image::RgbImage;

/// Una copia reducida y desenfocada del fondo.
pub struct Level {
    width: usize,
    height: usize,
    factor: f32,
    pixels: Vec<[f32; 3]>,
}

impl Level {
    /// Reduce `factor` veces y pasa tres cajas de radio `radius` (en px de la copia reducida).
    pub fn new(image: &RgbImage, factor: usize, radius: usize) -> Self {
        let (width, height, mut pixels) = shrink(image, factor.max(1));
        for _ in 0..3 {
            pixels = box_pass(&pixels, width, height, radius, Axis::Horizontal);
            pixels = box_pass(&pixels, width, height, radius, Axis::Vertical);
        }
        Self {
            width,
            height,
            factor: factor.max(1) as f32,
            pixels,
        }
    }

    /// Color en (`x`, `y`), en px de la imagen original.
    pub fn sample(&self, x: f32, y: f32) -> [f32; 3] {
        let fx = (x / self.factor - 0.5).clamp(0.0, (self.width - 1) as f32);
        let fy = (y / self.factor - 0.5).clamp(0.0, (self.height - 1) as f32);
        let (left, top) = (fx.floor() as usize, fy.floor() as usize);
        let (right, bottom) = (
            (left + 1).min(self.width - 1),
            (top + 1).min(self.height - 1),
        );
        let (tx, ty) = (fx - left as f32, fy - top as f32);
        let at = |px: usize, py: usize| self.pixels[py * self.width + px];
        let (a, b, c, d) = (
            at(left, top),
            at(right, top),
            at(left, bottom),
            at(right, bottom),
        );
        let mut color = [0.0; 3];
        for channel in 0..3 {
            let upper = a[channel] + (b[channel] - a[channel]) * tx;
            let lower = c[channel] + (d[channel] - c[channel]) * tx;
            color[channel] = upper + (lower - upper) * ty;
        }
        color
    }
}

#[derive(Clone, Copy)]
enum Axis {
    Horizontal,
    Vertical,
}

/// Media de cada bloque de `factor` × `factor` px. Siempre devuelve al menos un píxel.
fn shrink(image: &RgbImage, factor: usize) -> (usize, usize, Vec<[f32; 3]>) {
    let (source_width, source_height) = (image.width() as usize, image.height() as usize);
    let width = source_width.div_ceil(factor).max(1);
    let height = source_height.div_ceil(factor).max(1);
    let raw = image.as_raw();
    let mut pixels = Vec::with_capacity(width * height);
    for cell_y in 0..height {
        for cell_x in 0..width {
            let mut sum = [0_u32; 3];
            let mut count = 0_u32;
            for y in (cell_y * factor)..((cell_y + 1) * factor).min(source_height) {
                for x in (cell_x * factor)..((cell_x + 1) * factor).min(source_width) {
                    let index = (y * source_width + x) * 3;
                    sum[0] += u32::from(raw[index]);
                    sum[1] += u32::from(raw[index + 1]);
                    sum[2] += u32::from(raw[index + 2]);
                    count += 1;
                }
            }
            let unit = 1.0 / (count.max(1) as f32 * 255.0);
            pixels.push(sum.map(|channel| channel as f32 * unit));
        }
    }
    (width, height, pixels)
}

/// Media móvil de `2 * radius + 1` px en un eje. En los bordes repite el último píxel.
fn box_pass(
    source: &[[f32; 3]],
    width: usize,
    height: usize,
    radius: usize,
    axis: Axis,
) -> Vec<[f32; 3]> {
    let taps = (2 * radius + 1) as f32;
    let mut out = Vec::with_capacity(source.len());
    for y in 0..height {
        for x in 0..width {
            let mut sum = [0.0_f32; 3];
            for offset in 0..=2 * radius {
                let (from_x, from_y) = match axis {
                    Axis::Horizontal => ((x + offset).saturating_sub(radius).min(width - 1), y),
                    Axis::Vertical => (x, (y + offset).saturating_sub(radius).min(height - 1)),
                };
                let pixel = source[from_y * width + from_x];
                sum = [sum[0] + pixel[0], sum[1] + pixel[1], sum[2] + pixel[2]];
            }
            out.push(sum.map(|channel| channel / taps));
        }
    }
    out
}
