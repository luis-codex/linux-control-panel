//! Rectángulo redondeado: a qué distancia del borde está un punto y hacia dónde mira ese borde.

pub struct RoundedRect {
    half: [f32; 2],
    radius: f32,
}

/// El borde más cercano a un punto.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    /// Distancia al borde en px: positiva dentro, negativa fuera.
    pub distance: f32,
    /// Hacia fuera, de longitud 1.
    pub normal: [f32; 2],
}

impl RoundedRect {
    pub fn new(width: f32, height: f32, radius: f32) -> Self {
        let half = [width / 2.0, height / 2.0];
        Self {
            half,
            radius: radius.min(half[0]).min(half[1]).max(0.0),
        }
    }

    /// (`x`, `y`) se mide desde la esquina superior izquierda del rectángulo.
    pub fn edge(&self, x: f32, y: f32) -> Edge {
        let (dx, dy) = (x - self.half[0], y - self.half[1]);
        let (side_x, side_y) = (dx.signum(), dy.signum());
        // Posición respecto al centro del arco de la esquina.
        let corner_x = dx.abs() - (self.half[0] - self.radius);
        let corner_y = dy.abs() - (self.half[1] - self.radius);
        if corner_x > 0.0 && corner_y > 0.0 {
            let length = corner_x.hypot(corner_y);
            Edge {
                distance: self.radius - length,
                normal: [side_x * corner_x / length, side_y * corner_y / length],
            }
        } else if corner_x > corner_y {
            Edge {
                distance: self.radius - corner_x,
                normal: [side_x, 0.0],
            }
        } else {
            Edge {
                distance: self.radius - corner_y,
                normal: [0.0, side_y],
            }
        }
    }
}
