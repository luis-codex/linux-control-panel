//! El volumen que asoma cuando cambia: una cápsula de cristal con el nombre de la salida de
//! audio y su pista entre dos altavoces, como la de macOS Tahoe, abajo y en el centro de la
//! pantalla. Solo se mira: no atiende al ratón, y lo que tenga debajo sigue respondiendo. Para
//! moverlo con el puntero está el panel de control.

use gpui::{AnyElement, Div, FontWeight, SharedString, div, prelude::*, px};

use crate::domain::layout::{
    HUD_FILL, HUD_GLYPH, HUD_RADIUS, HUD_TICK, HUD_TICKS, HUD_TRACK, Rect,
};
use crate::domain::motion::{Pose, snap};
use crate::domain::theme::Color;
use crate::ui::panels::{Frame, Knob};
use crate::ui::shared::assets::Icon;
use crate::ui::shared::scene::Scene;
use crate::ui::shared::widgets::{glass, icon, paint};

/// Lo que se lee donde iría el nombre de la salida mientras no se sabe cuál es.
const UNNAMED: &str = "Volumen";
/// Cuerpo de la letra del nombre.
const NAME_SIZE: f32 = 12.0;

/// La cápsula, con la pose de a medio aparecer.
pub fn render(frame: &Frame, scene: &mut Scene, pose: Pose) -> AnyElement {
    let Frame {
        shell,
        tokens,
        layout,
        ..
    } = *frame;
    let state = shell.state();
    let (sound, scale) = (state.sound, scene.scale());
    let place = layout.hud();
    let image = scene.sheet(tokens, place.capsule, HUD_RADIUS);
    // En px enteros de la pantalla: lo que lleva sube con ella, todo a la vez.
    let capsule = Rect {
        y: snap(place.capsule.y + pose.rise, scale),
        ..place.capsule
    };
    // Lo de dentro va en px de la cápsula.
    let at = |rect: Rect| {
        div()
            .absolute()
            .left(px(rect.x - place.capsule.x))
            .top(px(rect.y - place.capsule.y))
            .w(px(rect.width))
            .h(px(rect.height))
    };
    let name = state
        .routes
        .output()
        .map_or_else(|| UNNAMED.to_string(), |device| device.label.clone());
    let line = |length: f32, thick: f32, color: Color| -> Div {
        div()
            .absolute()
            .left_0()
            .top(px((HUD_FILL - thick) / 2.0))
            .w(px(length))
            .h(px(thick))
            .rounded_full()
            .bg(paint(color))
    };
    // Lo lleno va con el mismo tirador que el deslizador del panel: llega a su sitio, no salta.
    let level = frame.levels.get(Knob::Loudness, sound.audible());
    let filled = snap(place.filled(level), scale);
    let ticks = (0..HUD_TICKS).map(|index| {
        let (x, y) = place.tick(index);
        div()
            .absolute()
            .left(px(x - HUD_TICK / 2.0 - place.capsule.x))
            .top(px(y - HUD_TICK / 2.0 - place.capsule.y))
            .size(px(HUD_TICK))
            .rounded_full()
            .bg(paint(tokens.track))
    });
    let quiet = if sound.muted {
        Icon::VolumeOff
    } else {
        Icon::VolumeNone
    };
    glass(capsule, HUD_RADIUS, image, tokens.shadow)
        .debug_selector(|| "hud".to_string())
        .opacity(pose.opacity)
        .child(
            at(place.name).child(
                div()
                    .debug_selector(|| "hud-name".to_string())
                    .text_size(px(NAME_SIZE))
                    .line_height(px(place.name.height))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(paint(tokens.label_dim))
                    .truncate()
                    .child(SharedString::from(name)),
            ),
        )
        .child(at(place.quiet).child(icon(quiet, HUD_GLYPH, tokens.label)))
        .child(
            at(place.track)
                .debug_selector(|| "hud-track".to_string())
                .child(line(place.track.width, HUD_TRACK, tokens.track))
                .when(filled > 0.0, |track| {
                    track.child(
                        line(filled, HUD_FILL, tokens.label)
                            .debug_selector(|| "hud-fill".to_string()),
                    )
                }),
        )
        .children(ticks)
        .child(at(place.loud).child(icon(Icon::Volume, HUD_GLYPH, tokens.label)))
        .into_any_element()
}
