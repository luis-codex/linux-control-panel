//! Piezas que comparten la barra, el panel, el buscador y el menú del sistema.

use std::sync::Arc;

use gpui::{
    AnyElement, BoxShadow, Div, FontWeight, Hsla, ObjectFit, RenderImage, Rgba, SharedString, Svg,
    div, img, prelude::*, px, svg,
};

use crate::domain::layout::Rect;
use crate::domain::system::System;
use crate::domain::theme::{Color, Shadow, Tokens};
use crate::ui::shared::assets::Icon;

/// El interruptor de dos posiciones: ancho y alto, lado de su tirador y aire que lo rodea.
const SWITCH: (f32, f32) = (38.0, 22.0);
const SWITCH_KNOB: f32 = 18.0;
const SWITCH_INSET: f32 = 2.0;

/// Cuánto se ve una pieza mientras se pulsa. Se atenúa en el mismo fotograma en que baja el
/// botón, sin esperar a que se suelte: así se sabe que la pulsación llegó.
pub const PRESSED: f32 = 0.78;

pub fn paint(color: Color) -> Hsla {
    Hsla::from(Rgba {
        r: color.r,
        g: color.g,
        b: color.b,
        a: color.a,
    })
}

pub fn icon(icon: Icon, size: f32, color: Color) -> Svg {
    svg()
        .data(icon.svg())
        .size(px(size))
        .flex_none()
        .text_color(paint(color))
}

/// El logotipo del sistema operativo. Un dibujo se pinta de un solo color, como los iconos de la
/// barra de macOS; una foto, tal cual. Si el sistema no trae logotipo, un icono neutro.
pub fn logo(system: &System, size: f32, color: Color) -> AnyElement {
    let neutral = move || {
        icon(Icon::Hexagon, size, color)
            .debug_selector(|| "logo-neutral".to_string())
            .into_any_element()
    };
    match &system.logo {
        Some(path) if system.logo_is_drawing() => svg()
            .external_path(path.to_string_lossy().into_owned())
            .size(px(size))
            .flex_none()
            .text_color(paint(color))
            .debug_selector(|| "logo-drawing".to_string())
            .into_any_element(),
        Some(path) => img(path.clone())
            .size(px(size))
            .flex_none()
            .object_fit(ObjectFit::Contain)
            .with_fallback(neutral)
            .debug_selector(|| "logo-picture".to_string())
            .into_any_element(),
        None => neutral(),
    }
}

pub fn drop_shadow(shadows: &[Shadow]) -> Vec<BoxShadow> {
    shadows
        .iter()
        .map(|shadow| {
            let color = paint(Color::BLACK.with_alpha(shadow.alpha));
            BoxShadow::new(px(0.0), px(shadow.y), color).blur_radius(px(shadow.blur))
        })
        .collect()
}

/// Una pieza de cristal ya pintada, en su sitio de la pantalla y con sus sombras.
pub fn glass(rect: Rect, radius: f32, image: Arc<RenderImage>, shadow: [Shadow; 2]) -> Div {
    div()
        .absolute()
        .left(px(rect.x))
        .top(px(rect.y))
        .w(px(rect.width))
        .h(px(rect.height))
        .rounded(px(radius))
        .shadow(drop_shadow(&shadow))
        // El cristal llena la pieza: si es de otro tamaño, como el de un aviso que se mueve, se
        // estira en vez de dejar un hueco.
        .child(
            img(image)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .object_fit(ObjectFit::Fill),
        )
}

/// Interruptor de dos posiciones, como el de los ajustes de macOS. `level`: 0, apagado; 1,
/// encendido; entre medias, a medio cambiar.
pub fn switch(tokens: &Tokens, level: f32) -> Div {
    let level = level.clamp(0.0, 1.0);
    let travel = SWITCH.0 - SWITCH_KNOB - 2.0 * SWITCH_INSET;
    div()
        .relative()
        .flex_none()
        .w(px(SWITCH.0))
        .h(px(SWITCH.1))
        .rounded_full()
        .bg(paint(tokens.track.mix(tokens.accent, level)))
        .child(
            div()
                .debug_selector(|| "switch-knob".to_string())
                .absolute()
                .left(px(SWITCH_INSET + travel * level))
                .top(px(SWITCH_INSET))
                .size(px(SWITCH_KNOB))
                .rounded_full()
                .bg(paint(Color::WHITE))
                .shadow(drop_shadow(&[Shadow {
                    y: 1.0,
                    blur: 3.0,
                    alpha: 0.28,
                }])),
        )
}

/// Interruptor redondo con su icono: el de apagado y el de encendido, que pueden ser el mismo.
/// `level`: 0, apagado; 1, encendido; entre medias, a medio cambiar. Con menos de 40 px es el
/// disco de un renglón.
pub fn toggle(tokens: &Tokens, [off, on]: [Icon; 2], level: f32, size: f32) -> Div {
    let level = level.clamp(0.0, 1.0);
    let glyph_size = match size {
        size if size >= 56.0 => 24.0,
        size if size >= 40.0 => 20.0,
        _ => 15.0,
    };
    let disc = div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded_full()
        .bg(paint(tokens.toggle_off.mix(tokens.toggle_on, level)))
        // Un disco blanco sobre cristal claro necesita algo que lo despegue.
        .when(level > 0.0, |disc| {
            disc.shadow(drop_shadow(&[Shadow {
                y: 1.0,
                blur: 4.0,
                alpha: 0.18 * level,
            }]))
        });
    if off == on {
        let ink = tokens.toggle_off_glyph.mix(tokens.toggle_on_glyph, level);
        return disc.child(icon(on, glyph_size, ink));
    }
    // Dos dibujos: el de apagado se funde mientras aparece el de encendido.
    let layer = |glyph: Icon, ink: Color, opacity: f32| {
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .opacity(opacity)
            .child(icon(glyph, glyph_size, ink))
    };
    disc.when(level < 1.0, |disc| {
        disc.child(layer(off, tokens.toggle_off_glyph, 1.0 - level))
    })
    .when(level > 0.0, |disc| {
        disc.child(layer(on, tokens.toggle_on_glyph, level))
    })
}

pub fn title(text: impl Into<SharedString>, color: Color) -> Div {
    div()
        .text_size(px(13.0))
        .line_height(px(16.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(paint(color))
        .truncate()
        .child(text.into())
}

pub fn caption(text: impl Into<SharedString>, color: Color) -> Div {
    div()
        .text_size(px(11.0))
        .line_height(px(14.0))
        .text_color(paint(color))
        .truncate()
        .child(text.into())
}
