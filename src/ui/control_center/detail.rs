//! El detalle de un control: su nombre, cómo volver a los controles y lo que se administra de
//! él, en renglones o, si es lo que se captura, en botones.

use gpui::{App, ClickEvent, Div, FontWeight, SharedString, Stateful, Window, div, prelude::*, px};

use super::capture;
use super::volume::{loudness_text, shown, slider};
use crate::domain::detail::{Detail, Glyph, Row};
use crate::domain::layout::{Control, DETAIL_DISC, DETAIL_PAD, DETAIL_ROW_RADIUS, DetailLine};
use crate::domain::radio::Radio;
use crate::domain::theme::Tokens;
use crate::ui::panels::{Frame, Knob};
use crate::ui::shared::assets::Icon;
use crate::ui::shared::widgets::{PRESSED, caption, icon, paint, switch, title, toggle};
use crate::ui::shell::Shell;

/// Aire a los lados de lo que no es un renglón: el título, los rótulos y los avisos.
const INSET: f32 = 16.0;
const CHEVRON: f32 = 16.0;
const LOCK: f32 = 13.0;
/// Lado de la flecha de un grupo que se pliega.
const FOLD: f32 = 14.0;

/// Los renglones del detalle de `detail`, de arriba abajo: de ellos sale el alto de su pieza.
pub(super) fn lines(shell: &Shell, detail: Detail) -> Vec<DetailLine> {
    let mut lines = vec![DetailLine::Header];
    if detail == Detail::Sound {
        lines.push(DetailLine::Slider);
    }
    for section in shell.sections(detail) {
        lines.push(match section.fold {
            Some(_) => DetailLine::Fold,
            None => DetailLine::Heading,
        });
        lines.extend(match detail {
            Detail::Capture => {
                let rows = section.rows.len().div_ceil(capture::PER_ROW);
                vec![DetailLine::Tiles; rows]
            }
            _ => vec![DetailLine::Row; section.rows.len()],
        });
    }
    // Los ajustes de la grabación van bajo los botones, cada uno en su renglón.
    let settings = match detail {
        Detail::Capture => shell.capture_settings().len(),
        _ => 0,
    };
    if settings > 0 {
        lines.push(DetailLine::Heading);
        lines.extend(vec![DetailLine::Row; settings]);
    }
    if shell.detail_note(detail).is_some() {
        lines.push(DetailLine::Note);
    }
    lines
}

pub(super) fn glyph(glyph: Glyph) -> Icon {
    match glyph {
        Glyph::Wifi => Icon::Wifi,
        Glyph::WifiFair => Icon::WifiFair,
        Glyph::WifiWeak => Icon::WifiWeak,
        Glyph::Bluetooth => Icon::Bluetooth,
        Glyph::Headphones => Icon::Headphones,
        Glyph::Speaker => Icon::Volume,
        Glyph::Display => Icon::Monitor,
        Glyph::Microphone => Icon::Mic,
        Glyph::Keyboard => Icon::Keyboard,
        Glyph::Mouse => Icon::Mouse,
        Glyph::Phone => Icon::Smartphone,
        Glyph::Computer => Icon::Laptop,
        Glyph::Gamepad => Icon::Gamepad,
        Glyph::Screen => Icon::Monitor,
        Glyph::Region => Icon::SquareDashed,
        Glyph::Window => Icon::AppWindow,
        Glyph::Record => Icon::RecordScreen,
        Glyph::RecordRegion => Icon::RecordRegion,
        Glyph::Stop => Icon::CircleStop,
    }
}

/// El contenido del detalle, para una pieza de `height` px de alto. Lo que va fijo arriba ocupa
/// `pinned`; si los renglones no caben en el resto, se desplazan.
pub(super) fn render(frame: &Frame, detail: Detail, height: f32, pinned: f32) -> Div {
    let Frame {
        shell,
        handle,
        tokens,
        layout,
        origin_x,
        ..
    } = *frame;
    let state = shell.state();
    let back = {
        let handle = handle.clone();
        div()
            .id("detail-back")
            .debug_selector(|| "detail-back".to_string())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(DETAIL_DISC))
            .rounded_full()
            .cursor_pointer()
            .hover(|back| back.bg(paint(tokens.selection)))
            .active(|back| back.opacity(PRESSED))
            .child(icon(Icon::ChevronLeft, CHEVRON, tokens.label))
            .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                handle.update(cx, |shell, cx| shell.show_detail(None, cx));
            })
    };
    let flips = |control: Control, radio: &Radio| {
        let handle = handle.clone();
        switch(tokens, frame.level(Knob::Control(control), radio.is_on()))
            .id("detail-switch")
            .debug_selector(|| "detail-switch".to_string())
            .when(radio.is_available(), |switch| {
                switch.cursor_pointer().on_click(
                    move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                        handle.update(cx, |shell, cx| shell.flip(control, cx));
                    },
                )
            })
            .into_any_element()
    };
    let trailing = match detail {
        Detail::Wifi => flips(Control::Wifi, &state.wifi),
        Detail::Bluetooth => flips(Control::Bluetooth, &state.bluetooth),
        Detail::Sound => caption(loudness_text(state.sound), tokens.label_dim).into_any_element(),
        Detail::Capture => div().into_any_element(),
    };
    let header = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.0))
        .h(px(DetailLine::Header.height()))
        .pl(px(INSET - 5.0))
        .pr(px(INSET))
        .child(back)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(15.0))
                .line_height(px(20.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(paint(tokens.label))
                .truncate()
                .child(detail.title()),
        )
        .child(trailing);
    let mut list = div()
        .id("detail-list")
        .flex()
        .flex_col()
        .h(px((height - pinned).max(0.0)))
        .overflow_y_scroll();
    let mut index = 0;
    let titled = |name: &'static str| {
        div()
            .flex()
            .flex_none()
            .items_end()
            .h(px(DetailLine::Heading.height()))
            .px(px(INSET))
            .pb(px(5.0))
            .child(heading(tokens, name))
    };
    for section in shell.sections(detail) {
        list = list.child(match section.fold {
            Some(open) => fold(frame, section.heading, open).into_any_element(),
            None => titled(section.heading).into_any_element(),
        });
        if detail == Detail::Capture {
            for some in section.rows.chunks(capture::PER_ROW) {
                list = list.child(capture::buttons(frame, some));
            }
            continue;
        }
        for entry in section.rows {
            list = list.child(row(frame, entry, index));
            index += 1;
        }
    }
    let settings = match detail {
        Detail::Capture => shell.capture_settings(),
        _ => Vec::new(),
    };
    if !settings.is_empty() {
        // Lo que se está grabando ya empezó con los suyos: se ven, pero no se tocan.
        let locked = shell.is_recording();
        list = list
            .child(titled(crate::domain::capture::SETTINGS))
            .children(
                settings
                    .iter()
                    .map(|setting| capture::setting(frame, setting, locked)),
            );
    }
    if let Some(note) = shell.detail_note(detail) {
        list = list.child(
            div()
                .debug_selector(|| "detail-note".to_string())
                .flex()
                .flex_none()
                .items_center()
                .h(px(DetailLine::Note.height()))
                .px(px(INSET))
                .child(caption(note, tokens.label_dim)),
        );
    }
    // Aire bajo el último renglón, también cuando se llega a él desplazando.
    let list = list.child(div().flex_none().h(px(DETAIL_PAD)));
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(header)
        .when(detail == Detail::Sound, |sheet| {
            sheet.child(
                div()
                    .flex()
                    .flex_none()
                    .flex_col()
                    .justify_center()
                    .h(px(DetailLine::Slider.height()))
                    .child(slider(
                        tokens,
                        state.sound,
                        frame.levels.get(Knob::Loudness, shown(state.sound)),
                        layout,
                        handle,
                        origin_x,
                    )),
            )
        })
        .child(list)
}

/// El título de un grupo.
fn heading(tokens: &Tokens, name: &'static str) -> Div {
    div()
        .text_size(px(11.0))
        .line_height(px(14.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(paint(tokens.label_dim))
        .child(name)
}

/// El título de un grupo que se pliega: se pulsa para ver sus renglones o para guardarlos.
fn fold(frame: &Frame, name: &'static str, open: bool) -> Stateful<Div> {
    let Frame { handle, tokens, .. } = *frame;
    let handle = handle.clone();
    let glyph = if open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    div()
        .id("detail-fold")
        .debug_selector(|| "detail-fold".to_string())
        .flex()
        .flex_none()
        .items_center()
        .h(px(DetailLine::Fold.height()))
        .mx(px(DETAIL_PAD))
        .px(px(INSET - DETAIL_PAD))
        .rounded(px(DETAIL_ROW_RADIUS))
        .cursor_pointer()
        .hover(|fold| fold.bg(paint(tokens.selection)))
        .active(|fold| fold.opacity(PRESSED))
        .child(div().flex_1().child(heading(tokens, name)))
        .child(icon(glyph, FOLD, tokens.label_dim))
        .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            handle.update(cx, |shell, cx| shell.fold_others(cx));
        })
}

/// Un renglón: su disco, su nombre y, si hay algo que decir, su estado debajo.
fn row(frame: &Frame, entry: Row, index: usize) -> Stateful<Div> {
    let Frame { handle, tokens, .. } = *frame;
    let handle = handle.clone();
    let level = frame.level(Knob::row(&entry.id), entry.lit);
    let id = entry.id;
    let name: SharedString = entry.title.into();
    div()
        .id(("detail-row", index))
        .debug_selector(move || format!("detail-row-{index}"))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.0))
        .h(px(DetailLine::Row.height()))
        .mx(px(DETAIL_PAD))
        .px(px(INSET - DETAIL_PAD))
        .rounded(px(DETAIL_ROW_RADIUS))
        .cursor_pointer()
        .hover(|row| row.bg(paint(tokens.selection)))
        .active(|row| row.opacity(PRESSED))
        .child(toggle(tokens, [glyph(entry.glyph); 2], level, DETAIL_DISC))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(text(tokens, name))
                .children(entry.note.map(|note| caption(note, tokens.label_dim))),
        )
        .when(entry.locked, |row| {
            row.child(icon(Icon::Lock, LOCK, tokens.label_dim))
        })
        .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            handle.update(cx, |shell, cx| shell.pick(&id, cx));
        })
}

/// El nombre de un renglón: como un título, pero sin tanto peso.
fn text(tokens: &Tokens, name: SharedString) -> Div {
    title(name, tokens.label).font_weight(FontWeight::MEDIUM)
}
