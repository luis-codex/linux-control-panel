//! El calendario del mes, como el de macOS: va bajo los avisos, en su pieza de cristal.

use std::sync::Arc;

use gpui::{AnyElement, Div, FontWeight, RenderImage, SharedString, div, prelude::*, px};

use crate::domain::calendar::{Month, WEEKDAYS, WEEKEND};
use crate::domain::layout::{MODULE_RADIUS, Rect};
use crate::domain::theme::{Color, Tokens};
use crate::ui::shared::widgets::{glass, paint};

/// Aire a los lados y arriba, y alto de cada renglón: el del mes, el de las iniciales de los
/// días y el de cada semana.
const SIDE: f32 = 11.0;
const TOP: f32 = 12.0;
const NAME: f32 = 18.0;
const INITIALS: f32 = 15.0;
const WEEK: f32 = 17.0;
/// Lo que el nombre del mes se mete para quedar a plomo con la primera inicial.
const NAME_INSET: f32 = 5.0;
/// Cuánto se ven los fines de semana frente a los demás días.
const WEEKEND_INK: f32 = 0.5;

/// Una casilla de la rejilla: una letra o un número, centrado en su columna.
fn cell(text: impl Into<SharedString>, height: f32, color: Color) -> Div {
    div()
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .h(px(height))
        .text_size(px(10.0))
        .line_height(px(12.0))
        .font_weight(FontWeight::BOLD)
        .text_color(paint(color))
        .child(text.into())
}

pub(super) fn render(
    tokens: &Tokens,
    month: &Month,
    rect: Rect,
    image: Arc<RenderImage>,
) -> AnyElement {
    let ink = |column: usize| {
        if column >= WEEKEND {
            tokens.label.with_alpha(WEEKEND_INK)
        } else {
            tokens.label
        }
    };
    let name = div()
        .flex()
        .items_center()
        .h(px(NAME))
        .pl(px(NAME_INSET))
        .text_size(px(11.0))
        .line_height(px(14.0))
        .font_weight(FontWeight::BOLD)
        .text_color(paint(tokens.alert))
        .child(month.name.to_uppercase());
    let initials = div().flex().children(
        WEEKDAYS
            .iter()
            .enumerate()
            .map(|(column, initial)| cell(*initial, INITIALS, ink(column))),
    );
    let weeks = month.weeks.iter().map(|week| {
        div()
            .flex()
            .children(week.iter().enumerate().map(|(column, day)| {
                match day {
                    None => cell("", WEEK, Color::TRANSPARENT),
                    // Hoy va en un disco rojo, como en el calendario de macOS.
                    Some(day) if *day == month.today => div()
                        .flex()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .h(px(WEEK))
                        .child(
                            cell(day.to_string(), WEEK, Color::WHITE)
                                .flex_none()
                                .w(px(WEEK))
                                .rounded_full()
                                .bg(paint(tokens.alert))
                                .debug_selector(|| "calendar-today".to_string()),
                        ),
                    Some(day) => cell(day.to_string(), WEEK, ink(column)),
                }
            }))
    });
    glass(rect, MODULE_RADIUS, image, tokens.shadow)
        .id("center-calendar")
        .debug_selector(|| "center-calendar".to_string())
        // Pulsar en el calendario no es pulsar fuera del centro.
        .occlude()
        .child(
            div()
                .size_full()
                .flex()
                .flex_col()
                .px(px(SIDE))
                .pt(px(TOP))
                .child(name)
                .child(initials)
                .children(weeks),
        )
        .into_any_element()
}
