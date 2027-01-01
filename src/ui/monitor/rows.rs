//! Cómo se pinta cada renglón del monitor.

use gpui::{AnyElement, Div, FontWeight, SharedString, div, prelude::*, px};

use super::{Entry, chart, share};
use crate::domain::layout::{CHART_SCALE, CORES, METER, MonitorLine, columns};
use crate::domain::theme::Tokens;
use crate::domain::vitals::{NEARLY_FULL, SPAN, lapse};
use crate::ui::shared::widgets::{caption, paint, title};

/// Radio de las barras de los hilos.
const BAR_RADIUS: f32 = 2.0;
/// Cuánto se ve el relleno de la barra de un hilo: es de la tinta del texto, algo más suave.
const FILL: f32 = 0.86;
/// Tamaño y alto de línea de los rótulos de una gráfica: su escala y su tiempo.
const HINT: (f32, f32) = (10.0, 12.0);
/// Dónde va, desde arriba de la gráfica, el rótulo del tope de su escala, y cuánto queda por
/// encima del pie de la gráfica el del cero: ninguno de los dos pisa lo que tiene al lado.
const SCALE_TOP: f32 = -4.0;
const SCALE_FOOT: f32 = 11.0;

/// Un rótulo de una gráfica: de su escala o de su tiempo.
fn hint(text: impl Into<SharedString>, tokens: &Tokens) -> Div {
    div()
        .text_size(px(HINT.0))
        .line_height(px(HINT.1))
        .font_weight(FontWeight::MEDIUM)
        .text_color(paint(tokens.label_dim))
        .whitespace_nowrap()
        .child(text.into())
}

/// Un nombre o una cifra de las de dentro de un grupo.
fn small(text: SharedString, tokens: &Tokens) -> Div {
    div()
        .text_size(px(12.0))
        .line_height(px(16.0))
        .text_color(paint(tokens.label))
        .truncate()
        .child(text)
}

pub(super) fn row(entry: Entry, tokens: &Tokens, width: f32) -> AnyElement {
    let line = div().flex_none().h(px(entry.line().height()));
    match entry {
        Entry::Title { name, value } => line
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(title(name, tokens.label).flex_1().min_w_0())
            .child(title(value, tokens.label).flex_none())
            .into_any_element(),
        Entry::Chart {
            vital,
            samples,
            tall,
        } => {
            let height = MonitorLine::plot(tall);
            // La escala, a la derecha: cada rótulo a la altura de su guía, y el del cero, sobre
            // la línea en la que se apoya la gráfica.
            let scale = [
                (share(1.0), SCALE_TOP),
                (share(0.5), chart::level(height, 0.5) - HINT.1 / 2.0),
                ("0".into(), height - SCALE_FOOT),
            ];
            let scale = scale
                .into_iter()
                .map(|(text, top)| hint(text, tokens).absolute().right_0().top(px(top)));
            line.flex()
                .child(
                    div()
                        .debug_selector(move || vital.selector().to_string())
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .child(chart::chart(samples, vital.color(tokens), tokens)),
                )
                .child(
                    div()
                        .relative()
                        .flex_none()
                        .w(px(CHART_SCALE))
                        .h_full()
                        .children(scale),
                )
                .into_any_element()
        }
        Entry::Axis => {
            // Van bajo la gráfica y no bajo su escala: el de la mitad, en la mitad del tiempo.
            let middle = div()
                .absolute()
                .left_0()
                .top_0()
                .w_full()
                .flex()
                .justify_center()
                .child(hint(lapse(SPAN / 2), tokens));
            line.pt(px(3.0))
                .child(
                    div()
                        .relative()
                        .w(px(width - CHART_SCALE))
                        .h(px(HINT.1))
                        .child(
                            hint(format!("hace {}", lapse(SPAN)), tokens)
                                .absolute()
                                .left_0()
                                .top_0(),
                        )
                        .child(middle)
                        .child(hint("ahora", tokens).absolute().right_0().top_0()),
                )
                .into_any_element()
        }
        Entry::Legend { name, note } => line
            .pt(px(6.0))
            .flex()
            .items_start()
            .gap(px(8.0))
            .child(
                caption(name, tokens.label)
                    .font_weight(FontWeight::MEDIUM)
                    .flex_1()
                    .min_w_0(),
            )
            .child(caption(note, tokens.label_dim).flex_none())
            .into_any_element(),
        Entry::Cores(cores) => {
            let Some(columns) = columns(cores.len(), width) else {
                return line.into_any_element();
            };
            let bars = cores.into_iter().map(|busy| {
                let busy = busy.clamp(0.0, 1.0);
                // Un hilo parado deja ver un px: que está, aunque no haga nada.
                let filled = (busy * CORES).round().max(1.0);
                let ink = if busy >= NEARLY_FULL {
                    tokens.alert
                } else {
                    tokens.label.with_alpha(tokens.label.a * FILL)
                };
                div()
                    .relative()
                    .flex_none()
                    .w(px(columns.bar))
                    .h(px(CORES))
                    .rounded(px(BAR_RADIUS))
                    .bg(paint(tokens.separator))
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .bottom_0()
                            .w_full()
                            .h(px(filled))
                            .rounded(px(BAR_RADIUS.min(filled / 2.0)))
                            .bg(paint(ink)),
                    )
            });
            line.debug_selector(|| "monitor-cores".to_string())
                .flex()
                .items_start()
                .gap(px(columns.gap))
                .pl(px(columns.inset))
                .children(bars)
                .into_any_element()
        }
        Entry::Name { name, value } => line
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(small(name, tokens).flex_1().min_w_0())
            .child(
                small(value, tokens)
                    .flex_none()
                    .font_weight(FontWeight::MEDIUM),
            )
            .into_any_element(),
        Entry::Meter(share) => {
            let share = share.clamp(0.0, 1.0);
            // Lo que no está vacío se ve, aunque sea un punto.
            let filled = if share > 0.0 {
                (share * width).round().max(METER)
            } else {
                0.0
            };
            // Un disco que se acaba avisa en rojo.
            let ink = if share >= NEARLY_FULL {
                tokens.alert
            } else {
                tokens.series.storage
            };
            line.flex()
                .items_center()
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(METER))
                        .rounded_full()
                        .bg(paint(tokens.track))
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top_0()
                                .w(px(filled))
                                .h_full()
                                .rounded_full()
                                .bg(paint(ink)),
                        ),
                )
                .into_any_element()
        }
        Entry::Note(text) => line
            .child(caption(text, tokens.label_dim))
            .into_any_element(),
        Entry::Separator => line
            .flex()
            .items_center()
            .child(div().w_full().h(px(1.0)).bg(paint(tokens.separator)))
            .into_any_element(),
    }
}
