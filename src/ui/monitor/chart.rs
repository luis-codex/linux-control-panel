//! La gráfica de una constante: su línea en los dos últimos minutos, lo que cae de ella, las
//! guías de la mitad y del tope, y un punto en la última lectura.

use gpui::{
    Bounds, Hsla, PathBuilder, Pixels, Window, canvas, fill, linear_color_stop, linear_gradient,
    point, prelude::*, px, size,
};

use crate::domain::layout::{CHART_BASE, CHART_DOT, CHART_LINE, Dot, Plot, Trace};
use crate::domain::theme::{Color, Tokens};
use crate::domain::vitals::KEPT;
use crate::ui::shared::widgets::paint;

/// Cuánto se ve lo que cae de la línea: arriba del todo de la gráfica y abajo del todo.
const WASH: (f32, f32) = (0.40, 0.02);
/// Cuánto se ve el halo del punto de la última lectura.
const HALO: f32 = 0.28;
/// A qué alturas van las guías: en el tope y en la mitad.
const GUIDES: [f32; 2] = [1.0, 0.5];
/// El trazo y el hueco de su línea discontinua, en px.
const DASH: (f32, f32) = (2.0, 3.0);

/// Dónde va la línea en una gráfica de ese tamaño. A la derecha se le guarda el halo del punto
/// de la última lectura, para que no se salga.
fn plot(width: f32, height: f32) -> Plot {
    Plot {
        width: (width - CHART_DOT.1).max(0.0),
        height,
        slots: KEPT,
        inset: CHART_LINE / 2.0,
    }
}

/// A qué altura queda `share`, de 0 a 1, en una gráfica de `height` px: ahí va su guía, y su
/// rótulo en la escala.
pub(super) fn level(height: f32, share: f32) -> f32 {
    plot(0.0, height).level(share)
}

/// La gráfica de `samples`, de 0 a 1 y de la más vieja a la más nueva. Ocupa lo que se le dé:
/// abajo del todo va la línea en la que se apoya.
pub(super) fn chart(samples: Vec<f32>, color: Color, tokens: &Tokens) -> impl IntoElement {
    let guide = paint(tokens.separator);
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| draw(bounds, &samples, color, guide, window),
    )
    .size_full()
}

fn draw(bounds: Bounds<Pixels>, samples: &[f32], color: Color, guide: Hsla, window: &mut Window) {
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height) - CHART_BASE;
    if width <= CHART_DOT.1 || height <= CHART_LINE {
        return;
    }
    let at = |dot: Dot| point(bounds.origin.x + px(dot.x), bounds.origin.y + px(dot.y));
    let plot = plot(width, height);
    for share in GUIDES {
        // Por el centro de una fila de px, para que salga nítida.
        let y = (plot.level(share) - 0.5).round() + 0.5;
        let mut dashes = PathBuilder::stroke(px(1.0)).dash_array(&[px(DASH.0), px(DASH.1)]);
        dashes.move_to(at(Dot { x: 0.0, y }));
        dashes.line_to(at(Dot { x: width, y }));
        stroke(dashes, guide, window);
    }
    let base = Bounds {
        origin: at(Dot { x: 0.0, y: height }),
        size: size(px(width), px(CHART_BASE)),
    };
    window.paint_quad(fill(base, guide));
    let Some(trace) = plot.trace(samples) else {
        return;
    };
    let shade = |alpha: f32| paint(color.with_alpha(color.a * alpha));
    // Con una sola lectura aún no hay línea: solo su punto.
    if !trace.bends.is_empty() {
        let mut wash = PathBuilder::fill();
        follow(&mut wash, &trace, &at);
        wash.line_to(at(Dot {
            x: trace.end().x,
            y: height,
        }));
        wash.line_to(at(Dot {
            x: trace.start.x,
            y: height,
        }));
        wash.close();
        // Se va de arriba abajo de la gráfica entera, no de esta línea: una constante baja
        // apenas lo lleva. El degradado se reparte en lo que ocupa el trazo: empieza en lo que
        // le toca a su punto más alto.
        let top = WASH.1 + (WASH.0 - WASH.1) * (height - trace.top()) / height;
        let fading = linear_gradient(
            180.0,
            linear_color_stop(shade(top), 0.0),
            linear_color_stop(shade(WASH.1), 1.0),
        );
        if let Ok(path) = wash.build() {
            window.paint_path(path, fading);
        }
        let mut line = PathBuilder::stroke(px(CHART_LINE));
        follow(&mut line, &trace, &at);
        stroke(line, shade(1.0), window);
    }
    let end = trace.end();
    for (radius, alpha) in [(CHART_DOT.1, HALO), (CHART_DOT.0, 1.0)] {
        let disc = Bounds {
            origin: at(Dot {
                x: end.x - radius,
                y: end.y - radius,
            }),
            size: size(px(2.0 * radius), px(2.0 * radius)),
        };
        window.paint_quad(fill(disc, shade(alpha)).corner_radii(px(radius)));
    }
}

/// Lleva un trazo por donde va la línea.
fn follow(builder: &mut PathBuilder, trace: &Trace, at: &impl Fn(Dot) -> gpui::Point<Pixels>) {
    builder.move_to(at(trace.start));
    for bend in &trace.bends {
        builder.cubic_bezier_to(at(bend.to), at(bend.leaving), at(bend.arriving));
    }
}

/// Pinta un trazo. Solo deja de poder trazarse con coordenadas que no sean números, y aquí son
/// lecturas ya acotadas dentro de la gráfica: si pasara, esa línea no se pinta y lo demás sí.
fn stroke(builder: PathBuilder, color: Hsla, window: &mut Window) {
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}
