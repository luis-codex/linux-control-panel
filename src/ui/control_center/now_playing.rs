//! «Lo que suena»: carátula, título y los tres botones del reproductor.

use gpui::{
    AnyElement, App, ClickEvent, Div, Entity, ObjectFit, SharedString, Window, div, img,
    linear_color_stop, linear_gradient, prelude::*, px,
};

use crate::domain::media::{NowPlaying, Transport};
use crate::domain::theme::{Color, Tokens};
use crate::ui::shared::assets::Icon;
use crate::ui::shared::widgets::{PRESSED, caption, icon, paint, title};
use crate::ui::shell::Shell;

pub(super) fn now_playing(
    tokens: &Tokens,
    track: Option<&NowPlaying>,
    handle: &Entity<Shell>,
) -> Div {
    let placeholder = move || {
        let cover = linear_gradient(
            135.0,
            linear_color_stop(paint(Color::hex(0xff_5e_8a)), 0.0),
            linear_color_stop(paint(Color::hex(0x6a_5c_ff)), 1.0),
        );
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(40.0))
            .rounded(px(11.0))
            .bg(cover)
            .child(icon(Icon::Music, 20.0, Color::WHITE))
            .into_any_element()
    };
    let artwork: AnyElement = match track.and_then(|track| track.artwork.clone()) {
        Some(path) => img(path)
            .flex_none()
            .size(px(40.0))
            .rounded(px(11.0))
            .object_fit(ObjectFit::Cover)
            .with_fallback(placeholder)
            .with_loading(placeholder)
            .into_any_element(),
        None => placeholder(),
    };
    let (name, artist): (SharedString, SharedString) = match track {
        Some(track) => (track.title.clone().into(), track.artist.clone().into()),
        None => ("Nada en reproducción".into(), "Abre un reproductor".into()),
    };
    let playing = track.is_some_and(|track| track.playing);
    let ink = if track.is_some() {
        tokens.label
    } else {
        tokens.label_dim
    };
    let button = |id: &'static str, glyph: Icon, size: f32, action: Transport| {
        let handle = handle.clone();
        let hover = paint(tokens.selection);
        div()
            .id(id)
            .debug_selector(|| id.to_string())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(32.0))
            .rounded_full()
            .child(icon(glyph, size, ink))
            .when(track.is_some(), |button| {
                button
                    .cursor_pointer()
                    .hover(|button| button.bg(hover))
                    .active(|button| button.opacity(PRESSED))
                    .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                        handle.update(cx, |shell, cx| shell.transport(action, cx));
                    })
            })
    };
    let toggle_glyph = if playing { Icon::Pause } else { Icon::Play };
    div()
        .size_full()
        .flex()
        .flex_col()
        .justify_between()
        .pt(px(14.0))
        .px(px(14.0))
        .pb(px(8.0))
        .child(artwork)
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(title(name, tokens.label))
                .child(caption(artist, tokens.label_dim)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(button(
                    "media-previous",
                    Icon::SkipBack,
                    20.0,
                    Transport::Previous,
                ))
                .child(button(
                    "media-toggle",
                    toggle_glyph,
                    22.0,
                    Transport::PlayPause,
                ))
                .child(button(
                    "media-next",
                    Icon::SkipForward,
                    20.0,
                    Transport::Next,
                )),
        )
}
