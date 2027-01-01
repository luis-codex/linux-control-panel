//! Los botones del detalle de captura: redondos y con su rótulo debajo, como los de Tahoe. Y,
//! bajo ellos, los ajustes de la grabación: cada uno en su renglón, con lo que lo cambia a la
//! derecha.

use gpui::{App, ClickEvent, Div, FontWeight, SharedString, Stateful, Window, div, prelude::*, px};

use super::detail::glyph;
use crate::domain::capture::{Pick, Segment, Setting, Tweak};
use crate::domain::detail::Row;
use crate::domain::layout::{DETAIL_PAD, DETAIL_ROW_RADIUS, DetailLine};
use crate::ui::panels::{Frame, Knob};
use crate::ui::shared::widgets::{PRESSED, caption, paint, switch, title, toggle};

/// Cuántos botones lleva una fila.
pub(super) const PER_ROW: usize = 3;
/// Diámetro de un botón.
const DISC: f32 = 44.0;
/// Aire a los lados de un ajuste: el de los títulos del detalle.
const INSET: f32 = 16.0;
/// Un segmento de un ajuste en el que se elige una cosa entre varias: su alto, y su ancho
/// según lo que digan los de su pista.
const SEGMENT_HEIGHT: f32 = 24.0;
const SEGMENT_WIDE: f32 = 52.0;
const SEGMENT_NARROW: f32 = 44.0;
/// Desde cuántas letras hace falta el ancho.
const LONG_LABEL: usize = 6;
/// La pista de los segmentos: su aire por dentro y su radio. El de un segmento es
/// concéntrico con él.
const TRACK_PAD: f32 = 2.0;
const TRACK_RADIUS: f32 = 9.0;
/// Cuánto se apaga un ajuste que ahora no se puede cambiar.
const LOCKED: f32 = 0.45;

/// Una fila de botones. Cada uno ocupa su tercio aunque la fila no se llene: así los de un grupo
/// quedan debajo de los del anterior.
pub(super) fn buttons(frame: &Frame, rows: &[Row]) -> Div {
    let width = (frame.layout.panel.width - 2.0 * DETAIL_PAD) / PER_ROW as f32;
    let row = div()
        .flex()
        .flex_none()
        .h(px(DetailLine::Tiles.height()))
        .px(px(DETAIL_PAD));
    rows.iter()
        .fold(row, |row, entry| row.child(button(frame, entry, width)))
}

fn button(frame: &Frame, entry: &Row, width: f32) -> Stateful<Div> {
    let Frame { handle, tokens, .. } = *frame;
    let handle = handle.clone();
    let level = frame.level(Knob::row(&entry.id), entry.lit);
    let id = entry.id.clone();
    let name = SharedString::from(format!("capture-{id}"));
    div()
        .id(name.clone())
        .debug_selector(move || name.to_string())
        .flex()
        .flex_col()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .w(px(width))
        .h_full()
        .rounded(px(DETAIL_ROW_RADIUS))
        .cursor_pointer()
        .hover(|button| button.bg(paint(tokens.selection)))
        .active(|button| button.opacity(PRESSED))
        .child(toggle(tokens, [glyph(entry.glyph); 2], level, DISC))
        .child(caption(entry.title.clone(), tokens.label))
        .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            handle.update(cx, |shell, cx| shell.pick(&id, cx));
        })
}

/// Un ajuste de la grabación: su nombre y, a la derecha, con qué se cambia. Con `locked` se
/// ve pero no se toca.
pub(super) fn setting(frame: &Frame, setting: &Setting, locked: bool) -> Div {
    let Frame { tokens, .. } = *frame;
    let control = match &setting.pick {
        Pick::OneOf(segments) => track(frame, segments, locked).into_any_element(),
        Pick::Switch { tweak, on } => flip(frame, *tweak, *on, locked).into_any_element(),
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .h(px(DetailLine::Row.height()))
        .px(px(INSET))
        .when(locked, |row| row.opacity(LOCKED))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(title(setting.title, tokens.label).font_weight(FontWeight::MEDIUM)),
        )
        .child(control)
}

/// Lo que nombra a lo que cambia `tweak`, y por dónde va entre apagado y encendido.
fn knob(frame: &Frame, tweak: Tweak, on: bool) -> (SharedString, f32) {
    let id = tweak.id();
    let level = frame.level(Knob::row(&id), on);
    (format!("capture-{id}").into(), level)
}

/// Lo que hace un clic en lo que cambia `tweak`.
fn tweaks(frame: &Frame, tweak: Tweak) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let handle = frame.handle.clone();
    move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
        handle.update(cx, |shell, cx| shell.tweak_recording(tweak, cx));
    }
}

/// Los segmentos de un ajuste, todos igual de anchos, en su pista.
fn track(frame: &Frame, segments: &[Segment], locked: bool) -> Div {
    let Frame { tokens, .. } = *frame;
    let long = |segment: &Segment| segment.label.chars().count() >= LONG_LABEL;
    let width = if segments.iter().any(long) {
        SEGMENT_WIDE
    } else {
        SEGMENT_NARROW
    };
    let track = div()
        .flex()
        .flex_none()
        .p(px(TRACK_PAD))
        .rounded(px(TRACK_RADIUS))
        .bg(paint(tokens.toggle_off));
    segments.iter().fold(track, |track, segment| {
        let (name, level) = knob(frame, segment.tweak, segment.chosen);
        let ink = tokens.label.mix(tokens.toggle_on_glyph, level);
        track.child(
            div()
                .id(name.clone())
                .debug_selector(move || name.to_string())
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .w(px(width))
                .h(px(SEGMENT_HEIGHT))
                .rounded(px(TRACK_RADIUS - TRACK_PAD))
                .bg(paint(tokens.toggle_on).opacity(level))
                .text_size(px(11.0))
                .line_height(px(14.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(paint(ink))
                .child(segment.label.clone())
                .when(!locked, |piece| {
                    piece
                        .cursor_pointer()
                        .active(|piece| piece.opacity(PRESSED))
                        .on_click(tweaks(frame, segment.tweak))
                }),
        )
    })
}

/// El interruptor de un ajuste de sí o no.
fn flip(frame: &Frame, tweak: Tweak, on: bool, locked: bool) -> Stateful<Div> {
    let (name, level) = knob(frame, tweak, on);
    switch(frame.tokens, level)
        .id(name.clone())
        .debug_selector(move || name.to_string())
        .when(!locked, |switch| {
            switch
                .cursor_pointer()
                .active(|switch| switch.opacity(PRESSED))
                .on_click(tweaks(frame, tweak))
        })
}
