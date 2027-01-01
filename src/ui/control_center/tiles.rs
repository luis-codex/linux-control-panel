//! Los controles del panel, cada uno en su pieza de cristal.

use std::sync::Arc;

use gpui::{
    App, ClickEvent, Div, RenderImage, SharedString, Stateful, Window, div, prelude::*, px,
};

use super::now_playing::now_playing;
use super::volume::{loudness_text, shown, slider};
use crate::domain::detail::Detail;
use crate::domain::layout::{Control, TOGGLE};
use crate::domain::radio::Radio;
use crate::domain::theme::{Appearance, Tokens};
use crate::domain::voice::Kind;
use crate::ui::panels::{Frame, Knob};
use crate::ui::shared::assets::Icon;
use crate::ui::shared::widgets::{PRESSED, caption, glass, icon, paint, title, toggle};

const UNAVAILABLE: &str = "No disponible";
const OFF: &str = "Desactivado";
const ON: &str = "Activado";
const FAILED: &str = "No se pudo cambiar";
/// Lado de la flecha que asoma en un control que se abre, al pasar el puntero.
const HINT: f32 = 14.0;
/// Lado del icono de un botón redondo.
const ROUND_GLYPH: f32 = 24.0;

/// Los controles en su sitio, con un cristal cada uno, en el orden de `Layout::controls`. Con
/// `live` atienden al ratón; mientras se apartan para dejar sitio a un detalle, ya no.
pub(super) fn render(frame: &Frame, glasses: &[Arc<RenderImage>], live: bool) -> Div {
    let Frame {
        shell,
        handle,
        tokens,
        layout,
        origin_x,
        ..
    } = *frame;
    let state = shell.state();
    // Pulsar entre dos controles no es pulsar fuera del panel.
    let gaps = div()
        .id("panel")
        .debug_selector(|| "panel".to_string())
        .absolute()
        .left(px(layout.panel.x))
        .top(px(layout.panel.y))
        .w(px(layout.panel.width))
        .h(px(layout.panel.height))
        .occlude();
    let mut panel = div().absolute().left_0().top_0().size_full().child(gaps);
    for (index, ((slot, rect), image)) in layout.controls.into_iter().zip(glasses).enumerate() {
        let control = slot.control;
        let group = SharedString::from(format!("control-{index}"));
        let tile = glass(rect, slot.radius(), image.clone(), tokens.shadow)
            .id(("control", index))
            .debug_selector(|| format!("control-{control:?}"))
            .group(group.clone())
            .occlude();
        let flips = || {
            let handle = handle.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                handle.update(cx, |shell, cx| shell.flip(control, cx));
            }
        };
        // Lo que no es el interruptor abre el detalle del control.
        let opens = |tile: Stateful<Div>| {
            let handle = handle.clone();
            let detail = Detail::of(control);
            pressable(tile).on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                handle.update(cx, |shell, cx| shell.show_detail(detail, cx));
            })
        };
        // Solo donde hay sitio: en las píldoras le quitaría letras al nombre.
        let hint = || {
            icon(Icon::ChevronRight, HINT, tokens.label_dim)
                .opacity(0.0)
                .group_hover(group.clone(), |style| style.opacity(1.0))
        };
        let failed = shell.is_troubled(control);
        let radio = |radio: &Radio, name: &'static str, on: Icon, off: Icon| {
            let text: SharedString = match radio {
                Radio::Unavailable => UNAVAILABLE.into(),
                Radio::Off => OFF.into(),
                Radio::On { link: None } if control == Control::Wifi => "Sin conexión".into(),
                Radio::On { link: None } => ON.into(),
                Radio::On { link: Some(link) } => link.clone().into(),
            };
            let level = frame.level(Knob::Control(control), radio.is_on());
            let switch = toggle(tokens, [off, on], level, TOGGLE)
                .id("toggle")
                .debug_selector(|| format!("toggle-{control:?}"))
                .when(live && radio.is_available(), |switch| {
                    // Encender o apagar no es abrir el detalle.
                    pressable(switch).occlude().on_click(flips())
                });
            pill(tokens, switch, name, text, failed)
        };
        // Dictar y grabar una reunión los hace Hex: su control va encendido mientras anda con
        // ello y dice cómo va. Se pulsa entero, y solo cuando hay algo que pedirle.
        let voice = |kind: Kind, glyph: Icon| {
            let face = shell.voice_face(kind);
            let level = frame.level(Knob::Control(control), face.lit);
            let disc = toggle(tokens, [glyph; 2], level, TOGGLE)
                .id("toggle")
                .debug_selector(|| format!("toggle-{control:?}"));
            // Si Hex no hizo lo pedido, lo que enseña ya lo dice con palabras que caben.
            pill(tokens, disc, kind.name(), face.text.into(), false)
        };
        let asks = |kind: Kind| live && shell.voice_is_live(kind);
        let tile = match control {
            Control::Wifi => {
                tile.when(live, opens)
                    .child(radio(&state.wifi, "Wi-Fi", Icon::Wifi, Icon::WifiOff))
            }
            Control::Bluetooth => tile.when(live, opens).child(radio(
                &state.bluetooth,
                "Bluetooth",
                Icon::Bluetooth,
                Icon::BluetoothOff,
            )),
            Control::Quiet => {
                let on = shell.center().is_quiet();
                let text = if on { ON } else { OFF };
                let level = frame.level(Knob::Control(control), on);
                let disc = toggle(tokens, [Icon::Moon; 2], level, TOGGLE)
                    .id("toggle")
                    .debug_selector(|| format!("toggle-{control:?}"));
                tile.when(live, |tile| pressable(tile).on_click(flips()))
                    .child(pill(tokens, disc, "No molestar", text.into(), failed))
            }
            Control::DarkMode => {
                let on = state.appearance == Appearance::Dark;
                let level = frame.level(Knob::Control(control), on);
                tile.when(live, |tile| pressable(tile).on_click(flips()))
                    .child(round(tokens, Icon::SunMoon, level, failed))
            }
            Control::Dictation => tile
                .when(asks(Kind::Dictation), |tile| {
                    pressable(tile).on_click(flips())
                })
                .child(voice(Kind::Dictation, Icon::Mic)),
            Control::Meeting => tile
                .when(asks(Kind::Meeting), |tile| {
                    pressable(tile).on_click(flips())
                })
                .child(voice(Kind::Meeting, Icon::Users)),
            // Se llena mientras se graba la pantalla.
            Control::Capture => {
                let level = frame.level(Knob::Control(control), shell.is_recording());
                tile.when(live, opens)
                    .child(round(tokens, Icon::Camera, level, failed))
            }
            Control::NowPlaying => tile.child(now_playing(tokens, state.media.as_ref(), handle)),
            Control::Sound => tile.when(live, opens).child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .px(px(crate::domain::layout::SLIDER_INSET))
                            .child(title("Sonido", tokens.label))
                            .child(hint())
                            .child(div().flex_1())
                            .child(caption(loudness_text(state.sound), tokens.label_dim)),
                    )
                    .child(slider(
                        tokens,
                        state.sound,
                        frame.levels.get(Knob::Loudness, shown(state.sound)),
                        layout,
                        handle,
                        origin_x,
                    )),
            ),
        };
        panel = panel.child(tile);
    }
    panel
}

/// Interruptor a la izquierda y dos líneas de texto.
fn pill(
    tokens: &Tokens,
    switch: Stateful<Div>,
    name: &'static str,
    state: SharedString,
    failed: bool,
) -> Div {
    let state = if failed { FAILED.into() } else { state };
    div()
        .size_full()
        .flex()
        .items_center()
        // El rótulo más largo, «No molestar», cabe con este aire y no con más.
        .gap(px(8.0))
        .pl(px(13.0))
        .pr(px(8.0))
        .child(switch)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(title(name, tokens.label))
                .child(caption(state, tokens.label_dim)),
        )
}

/// Un botón redondo: no le cabe más que su icono. Encendido se llena, como los de Tahoe; si lo
/// que hace no salió, el icono lo dice en rojo.
fn round(tokens: &Tokens, glyph: Icon, level: f32, failed: bool) -> Div {
    let level = level.clamp(0.0, 1.0);
    let fill = tokens.toggle_on.with_alpha(tokens.toggle_on.a * level);
    let ink = if failed {
        tokens.alert
    } else {
        tokens.toggle_off_glyph.mix(tokens.toggle_on_glyph, level)
    };
    div()
        .size_full()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(paint(fill))
        .child(icon(glyph, ROUND_GLYPH, ink))
}

/// Una pieza que se pulsa entera: lleva la mano y se atenúa mientras baja el botón.
fn pressable(tile: Stateful<Div>) -> Stateful<Div> {
    tile.cursor_pointer().active(|tile| tile.opacity(PRESSED))
}
