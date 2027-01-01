//! El buscador, como Spotlight: se escribe, salen las aplicaciones y se abren. Una cuenta da
//! su resultado.

use std::sync::Arc;

use gpui::{
    AnyElement, App, ClickEvent, Div, Entity, FontWeight, ObjectFit, RenderImage, SharedString,
    Stateful, Window, div, img, prelude::*, px,
};

use crate::domain::launcher::Hit;
use crate::domain::layout::{Rect, SHEET_RADIUS, SPOTLIGHT_FIELD, SPOTLIGHT_ROW};
use crate::domain::theme::Tokens;
use crate::ui::FONT_DISPLAY;
use crate::ui::shared::assets::Icon;
use crate::ui::shared::widgets::{PRESSED, glass, icon, paint};
use crate::ui::shell::Shell;

const PLACEHOLDER: &str = "Buscar aplicaciones";

/// `rect` es el sitio del buscador con las filas que tiene ahora, e `image` su cristal.
pub fn render(
    shell: &Shell,
    handle: &Entity<Shell>,
    tokens: &Tokens,
    rect: Rect,
    image: Arc<RenderImage>,
) -> Stateful<Div> {
    let typed = |text: SharedString, color| {
        div()
            .font_family(FONT_DISPLAY)
            .text_size(px(22.0))
            .line_height(px(28.0))
            .text_color(paint(color))
            .child(text)
    };
    let caret = div()
        .flex_none()
        .w(px(2.0))
        .h(px(24.0))
        .mx(px(1.0))
        .rounded_full()
        .bg(paint(tokens.accent));
    let query = shell.query();
    let field = div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(SPOTLIGHT_FIELD))
        .px(px(20.0))
        .overflow_hidden()
        .child(icon(Icon::Search, 22.0, tokens.label_dim))
        .child(div().flex_none().w(px(12.0)))
        .when(!query.is_empty(), |field| {
            field.child(typed(query.to_string().into(), tokens.label))
        })
        .child(caret)
        .when(query.is_empty(), |field| {
            field.child(typed(PLACEHOLDER.into(), tokens.label_dim))
        });
    let hits = shell.hits();
    let rows = hits
        .iter()
        .enumerate()
        .map(|(index, hit)| row(tokens, handle, index, hit, index == shell.selected()));
    let results = (!hits.is_empty()).then(|| {
        [
            div()
                .flex_none()
                .h(px(1.0))
                .mx(px(16.0))
                .bg(paint(tokens.separator)),
            div()
                .flex()
                .flex_col()
                .px(px(8.0))
                .pt(px(4.0))
                .children(rows),
        ]
    });
    glass(rect, SHEET_RADIUS, image, tokens.shadow)
        .id("spotlight")
        .debug_selector(|| "spotlight".to_string())
        .occlude()
        .child(
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(field)
                .children(results.into_iter().flatten()),
        )
}

fn row(
    tokens: &Tokens,
    handle: &Entity<Shell>,
    index: usize,
    hit: &Hit,
    selected: bool,
) -> Stateful<Div> {
    let tile = |glyph: Icon| {
        let (fill, ink) = (tokens.toggle_off, tokens.label);
        move || {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(28.0))
                .rounded(px(7.0))
                .bg(paint(fill))
                .child(icon(glyph, 16.0, ink))
                .into_any_element()
        }
    };
    let (picture, name, kind): (AnyElement, SharedString, &'static str) = match hit {
        Hit::Answer { result } => (
            tile(Icon::Calculator)(),
            format!("= {result}").into(),
            "Calculadora",
        ),
        Hit::App(app) => {
            let generic = tile(Icon::AppWindow);
            let picture = match &app.icon_path {
                Some(path) => img(path.clone())
                    .flex_none()
                    .size(px(28.0))
                    .object_fit(ObjectFit::Contain)
                    .with_fallback(generic)
                    .with_loading(generic)
                    .into_any_element(),
                None => generic(),
            };
            (picture, app.name.clone().into(), "Aplicación")
        }
        Hit::Web { query } => (
            tile(Icon::Globe)(),
            format!("Buscar «{query}» en la web").into(),
            "Web",
        ),
    };
    let highlight = paint(tokens.selection);
    let handle = handle.clone();
    div()
        .id(("hit", index))
        .debug_selector(move || format!("hit-{index}"))
        .flex()
        .flex_none()
        .items_center()
        .h(px(SPOTLIGHT_ROW))
        .cursor_pointer()
        .active(|row| row.opacity(PRESSED))
        .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            handle.update(cx, |shell, cx| shell.open_hit(index, cx));
        })
        .child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(12.0))
                .h(px(SPOTLIGHT_ROW - 4.0))
                .px(px(10.0))
                .rounded(px(14.0))
                .when(selected, |row| row.bg(highlight))
                .hover(|row| row.bg(highlight))
                .child(picture)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(14.0))
                        .line_height(px(18.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(paint(tokens.label))
                        .truncate()
                        .child(name),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(12.0))
                        .line_height(px(16.0))
                        .text_color(paint(tokens.label_dim))
                        .child(kind),
                ),
        )
}
