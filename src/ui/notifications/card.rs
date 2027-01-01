//! Una tarjeta de aviso: la misma bajo la barra y en el centro de notificaciones.

use std::sync::Arc;

use gpui::{
    AnyElement, App, ClickEvent, Entity, FontWeight, ObjectFit, RenderImage, SharedString, Window,
    div, img, prelude::*, px,
};

use crate::domain::clock::Moment;
use crate::domain::layout::{
    NOTICE_BUTTONS, NOTICE_HEAD, NOTICE_ICON, NOTICE_LINE, NOTICE_PAD, NOTICE_RADIUS, NOTICE_SPACE,
    NOTICE_TITLE, NoticeShape, Rect,
};
use crate::domain::notifications::Notice;
use crate::domain::theme::Tokens;
use crate::ui::shared::assets::Icon;
use crate::ui::shared::widgets::{PRESSED, caption, glass, icon, paint, title};
use crate::ui::shell::Shell;

/// Lado del disco que quita un aviso y de su aspa, y alto de un botón.
const CLOSE: f32 = 18.0;
const CROSS: f32 = 10.0;
const BUTTON: f32 = 26.0;
/// Lo que se dice de quién avisa cuando no lo dice él.
const SOMEONE: &str = "Aviso";

/// Dónde se enseña una tarjeta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    /// Asomando bajo la barra.
    Banner,
    /// Guardada en el centro de notificaciones.
    Center,
}

impl Where {
    /// Con qué empiezan los nombres de sus piezas, para los tests.
    const fn name(self) -> &'static str {
        match self {
            Self::Banner => "banner",
            Self::Center => "notice",
        }
    }
}

pub struct Card<'a> {
    pub notice: &'a Notice,
    pub place: Where,
    /// Dónde va, en px de quien la contiene.
    pub rect: Rect,
    pub image: Arc<RenderImage>,
    /// Atiende al ratón: uno que se está yendo ya no.
    pub live: bool,
    pub opacity: f32,
    /// Es el que se ve de un grupo plegado: pulsarlo despliega el grupo, y su disco los quita
    /// todos.
    pub piled: bool,
}

/// La tarjeta: el icono de quien avisa, cuándo, el título, el cuerpo y sus botones. Pulsarla es
/// abrir el aviso; el disco que asoma con el puntero lo quita sin más.
pub fn render(card: Card, tokens: &Tokens, handle: &Entity<Shell>, now: &Moment) -> AnyElement {
    let Card {
        notice,
        place,
        rect,
        image,
        live,
        opacity,
        piled,
    } = card;
    let (id, name) = (notice.id, place.name());
    let message = &notice.message;
    let shape = NoticeShape::of(message);
    let group = SharedString::from(format!("{name}-{id}"));
    type Act = fn(&mut Shell, u32, &mut gpui::Context<Shell>);
    let (opens, closes): (Act, Act) = if piled {
        (Shell::unfold_around, Shell::clear_around)
    } else {
        (Shell::open_notice, Shell::dismiss_notice)
    };
    let does = |act: Act| {
        let handle = handle.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            handle.update(cx, |shell, cx| act(shell, id, cx));
        }
    };
    // Lo que se enseña si no hay icono, o mientras llega: solo lleva colores, así que vale
    // también para cuando la imagen termine de leerse.
    let (disc, glyph) = (tokens.toggle_off, tokens.toggle_off_glyph);
    let bell = move || {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(NOTICE_ICON))
            .rounded_full()
            .bg(paint(disc))
            .child(icon(Icon::Bell, 18.0, glyph))
            .into_any_element()
    };
    let picture = match &message.icon {
        Some(path) => img(path.clone())
            .flex_none()
            .size(px(NOTICE_ICON))
            .object_fit(ObjectFit::Contain)
            .with_fallback(bell)
            .with_loading(bell)
            .into_any_element(),
        None => bell(),
    };
    let app = match message.app.as_str() {
        "" => SOMEONE.to_string(),
        app => app.to_string(),
    };
    // Con el puntero encima, donde decía cuándo llegó asoma el disco que lo quita.
    let stamp = caption(notice.age(now), tokens.label_dim)
        .flex_none()
        .group_hover(group.clone(), |style| style.opacity(0.0));
    let close = div()
        .id("close")
        .debug_selector(move || format!("{name}-close-{id}"))
        .absolute()
        .right_0()
        .top(px((NOTICE_HEAD - CLOSE) / 2.0))
        .flex()
        .items_center()
        .justify_center()
        .size(px(CLOSE))
        .rounded_full()
        .bg(paint(tokens.toggle_off))
        .opacity(0.0)
        .group_hover(group.clone(), |style| style.opacity(1.0))
        .child(icon(Icon::X, CROSS, tokens.label))
        .when(live, |close| {
            // Quitarlo no es abrirlo.
            close.cursor_pointer().occlude().on_click(does(closes))
        });
    let head = div()
        .relative()
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(NOTICE_HEAD))
        .child(caption(app, tokens.label_dim).flex_1().min_w_0())
        .child(stamp)
        .child(close);
    let summary = div()
        .flex()
        .items_center()
        .h(px(NOTICE_TITLE))
        .child(title(message.summary.clone(), tokens.label).w_full());
    let body = (shape.body_lines > 0).then(|| {
        div()
            .h(px(shape.body_lines as f32 * NOTICE_LINE))
            .overflow_hidden()
            .text_size(px(13.0))
            .line_height(px(NOTICE_LINE))
            .text_color(paint(tokens.label))
            .line_clamp(shape.body_lines)
            .child(message.body.clone())
    });
    let hover = paint(tokens.selection);
    let buttons = shape.buttons.then(|| {
        let buttons = notice.buttons().enumerate().map(|(index, action)| {
            let (key, pressed) = (action.key.clone(), action.key.clone());
            let handle = handle.clone();
            div()
                .id(("action", index))
                .debug_selector(move || format!("{name}-action-{id}-{key}"))
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .justify_center()
                .h(px(BUTTON))
                .px(px(10.0))
                .rounded_full()
                .bg(paint(tokens.toggle_off))
                .hover(move |button| button.bg(hover))
                .text_size(px(12.0))
                .line_height(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(paint(tokens.label))
                .child(div().truncate().child(action.label.clone()))
                .when(live, |button| {
                    // Elegir una acción no es pulsar el aviso entero.
                    button
                        .cursor_pointer()
                        .occlude()
                        .active(|button| button.opacity(PRESSED))
                        .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                            handle.update(cx, |shell, cx| shell.invoke_notice(id, &pressed, cx));
                        })
                })
        });
        div()
            .flex()
            .items_end()
            .gap(px(8.0))
            .h(px(NOTICE_BUTTONS))
            .children(buttons)
    });
    let text = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .child(head)
        .child(summary)
        .children(body);
    let top = div()
        .flex()
        .items_start()
        // Sin cuerpo, el texto es más bajo que el icono: van centrados.
        .when(shape.body_lines == 0, |top| top.items_center())
        .gap(px(NOTICE_SPACE))
        .child(picture)
        .child(text);
    let holds = {
        let handle = handle.clone();
        move |over: &bool, _: &mut Window, cx: &mut App| {
            handle.update(cx, |shell, cx| shell.hold_banner(id, *over, cx));
        }
    };
    glass(rect, NOTICE_RADIUS, image, tokens.shadow)
        .id((name, id as usize))
        .debug_selector(move || format!("{name}-{id}"))
        .group(group)
        .opacity(opacity)
        // Pulsar en un aviso no es pulsar en lo que tape, ni fuera de los paneles. Uno que se
        // está yendo ya no se toca: lo que tenga debajo responde.
        .when(live, |card| {
            card.occlude()
                .cursor_pointer()
                .active(|card| card.opacity(PRESSED))
                .on_click(does(opens))
        })
        // Mientras el puntero está encima, el que asoma no se va.
        .when(live && place == Where::Banner, |card| card.on_hover(holds))
        .child(
            div()
                .size_full()
                .flex()
                .flex_col()
                .p(px(NOTICE_PAD))
                .child(top)
                .children(buttons),
        )
        .into_any_element()
}
