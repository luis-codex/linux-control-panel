//! El volumen del panel: se silencia con el icono y se arrastra por la pista. El mismo deslizador
//! va en el control y en su detalle, que ocupan el ancho entero del panel.

use gpui::{
    App, ClickEvent, Context, Div, Empty, Entity, MouseButton, MouseDownEvent, Stateful, Window,
    div, prelude::*, px,
};

use crate::domain::layout::{KNOB, Layout, SLIDER_GAP, SLIDER_GLYPH, SLIDER_INSET};
use crate::domain::sound::{Level, Loudness, Sound};
use crate::domain::theme::{Color, Shadow, Tokens};
use crate::ui::shared::assets::Icon;
use crate::ui::shared::widgets::{PRESSED, drop_shadow, icon, paint};
use crate::ui::shell::Shell;

/// Lo que se arrastra al mover el volumen.
struct VolumeGrip;

/// Mientras se arrastra el volumen no hay nada que enseñar junto al puntero.
struct NoPreview;

impl Render for NoPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// Cuánto suena, en palabras: lo que se lee junto al nombre del control.
pub(super) fn loudness_text(sound: Sound) -> String {
    if sound.muted {
        "Silenciado".to_string()
    } else {
        format!("{} %", sound.level.percent())
    }
}

/// Hasta dónde llega el tirador, de 0 a 1: silenciado, se queda al principio de la pista.
pub(super) fn shown(sound: Sound) -> f32 {
    sound.audible()
}

/// El deslizador: icono que silencia, pista fina y tirador en cápsula que se arrastra. El
/// tirador se pinta en `shown`, que puede ir aún camino de donde dice `sound`.
pub(super) fn slider(
    tokens: &Tokens,
    sound: Sound,
    shown: f32,
    layout: &Layout,
    handle: &Entity<Shell>,
    origin_x: f32,
) -> Div {
    let track = layout.sound_track();
    let knob_x = track.knob_offset(shown.clamp(0.0, 1.0));
    let glyph = match sound.loudness() {
        Loudness::Silent => Icon::VolumeOff,
        Loudness::Quiet => Icon::VolumeLow,
        Loudness::Loud => Icon::Volume,
    };
    let line = |length: f32, color| {
        div()
            .absolute()
            .left_0()
            .top(px(6.0))
            .w(px(length))
            .h(px(6.0))
            .rounded_full()
            .bg(paint(color))
    };
    let knob = div()
        .debug_selector(|| "sound-knob".to_string())
        .absolute()
        .left(px(knob_x))
        .top_0()
        .w(px(KNOB.0))
        .h(px(KNOB.1))
        .rounded_full()
        .bg(paint(Color::WHITE))
        .shadow(drop_shadow(&[Shadow {
            y: 1.0,
            blur: 4.0,
            alpha: 0.30,
        }]));
    // El volumen que deja el tirador bajo el puntero, que llega en px de la ventana.
    let turns = |handle: &Entity<Shell>| {
        let handle = handle.clone();
        move |pointer_x: gpui::Pixels, cx: &mut App| {
            let level = Level::new(track.value_at(f32::from(pointer_x) + origin_x));
            handle.update(cx, |shell, cx| shell.set_volume(level, cx));
        }
    };
    let (press, drag) = (turns(handle), turns(handle));
    let mute = {
        let handle = handle.clone();
        // El relleno agranda la zona que se pulsa sin mover el icono.
        div()
            .id("sound-mute")
            .debug_selector(|| "sound-mute".to_string())
            .flex_none()
            .p(px(4.0))
            .m(px(-4.0))
            .rounded_full()
            .cursor_pointer()
            // Silenciar no es pulsar la pieza en la que va.
            .occlude()
            .active(|button| button.opacity(PRESSED))
            .child(icon(glyph, SLIDER_GLYPH, tokens.track_glyph))
            .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                handle.update(cx, |shell, cx| shell.toggle_mute(cx));
            })
    };
    let slider: Stateful<Div> = div()
        .id("sound-track")
        .debug_selector(|| "sound-track".to_string())
        .relative()
        .flex_none()
        .w(px(track.width))
        .h(px(KNOB.1))
        .cursor_pointer()
        // Mover el volumen tampoco.
        .occlude()
        .child(line(track.width, tokens.track))
        .child(line(knob_x + KNOB.0 / 2.0, tokens.track_fill))
        .child(knob)
        .on_mouse_down(
            MouseButton::Left,
            move |event: &MouseDownEvent, _: &mut Window, cx: &mut App| {
                press(event.position.x, cx);
            },
        )
        .on_drag(VolumeGrip, |_, _, _, cx| cx.new(|_| NoPreview))
        .on_drag_move::<VolumeGrip>(move |event, _, cx| drag(event.event.position.x, cx));
    div()
        .flex()
        .items_center()
        .gap(px(SLIDER_GAP))
        .px(px(SLIDER_INSET))
        .child(mute)
        .child(slider)
}
