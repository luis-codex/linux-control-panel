//! El panel de control: controles de cristal que flotan sobre lo que haya detrás, que se ve
//! desenfocado a su alrededor, como en macOS Tahoe. Cada control lee su estado del sistema y lo
//! cambia de verdad, y los que dan para más que un interruptor se abren para enseñar su detalle.

use gpui::{Div, div, img, prelude::*, px};

use crate::domain::capture::Pick;
use crate::domain::detail::Detail;
use crate::domain::layout::{Control, DetailPlace, HAZE_PAD, Layout, Rect, SHEET_RADIUS};
use crate::domain::motion::{Pose, level};
use crate::domain::theme::Appearance;
use crate::domain::unfold::Shape;
use crate::domain::voice::Kind;
use crate::ui::panels::{Frame, Knob};
use crate::ui::shared::scene::Scene;
use crate::ui::shared::widgets::glass;
use crate::ui::shell::Shell;

mod capture;
mod detail;
mod now_playing;
mod tiles;
mod volume;

/// Dónde va el detalle de `detail` con lo que ahora enseñaría.
pub fn detail_place(shell: &Shell, layout: &Layout, detail: Detail) -> DetailPlace {
    layout.detail(&detail::lines(shell, detail))
}

/// El detalle que el panel debe enseñar y el alto de su pieza: a dónde va su transición.
pub fn wanted(shell: &Shell, layout: &Layout) -> Option<(Detail, f32)> {
    let detail = shell.detail()?;
    Some((detail, detail_place(shell, layout, detail).sheet.height))
}

/// Lo que ocupa el panel en la pantalla: sus controles y, si enseña un detalle, su pieza.
pub fn body(shell: &Shell, layout: &Layout) -> Rect {
    let height = wanted(shell, layout).map_or(0.0, |(_, height)| height);
    Rect {
        height: height.max(layout.panel.height),
        ..layout.panel
    }
}

/// Los controles del panel que cambian con movimiento, cada uno con dónde está: los
/// interruptores, el tirador del volumen y los discos de los renglones del detalle abierto.
/// Mientras se arrastra (`dragging`), el tirador no está entre ellos: va con el puntero.
pub fn knobs(shell: &Shell, dragging: bool) -> Vec<(Knob, f32)> {
    let state = shell.state();
    let dark = state.appearance == Appearance::Dark;
    let mut knobs = vec![
        (Knob::Control(Control::Wifi), level(state.wifi.is_on())),
        (
            Knob::Control(Control::Bluetooth),
            level(state.bluetooth.is_on()),
        ),
        (
            Knob::Control(Control::Quiet),
            level(shell.center().is_quiet()),
        ),
        (Knob::Control(Control::DarkMode), level(dark)),
        (Knob::Control(Control::Capture), level(shell.is_recording())),
    ];
    // Los de la voz van encendidos mientras Hex anda con lo suyo.
    knobs.extend(Kind::ALL.map(|kind| {
        let lit = shell.voice_face(kind).lit;
        (Knob::Control(kind.control()), level(lit))
    }));
    if !dragging {
        knobs.push((Knob::Loudness, volume::shown(state.sound)));
    }
    if let Some(detail) = shell.detail() {
        let rows = shell
            .sections(detail)
            .into_iter()
            .flat_map(|section| section.rows);
        knobs.extend(rows.map(|row| (Knob::row(&row.id), level(row.lit))));
        // Y lo que cambia cada ajuste de la grabación.
        if detail == Detail::Capture {
            for setting in shell.capture_settings() {
                match setting.pick {
                    Pick::OneOf(segments) => knobs.extend(
                        segments
                            .iter()
                            .map(|segment| (Knob::row(&segment.tweak.id()), level(segment.chosen))),
                    ),
                    Pick::Switch { tweak, on } => knobs.push((Knob::row(&tweak.id()), level(on))),
                }
            }
        }
    }
    knobs
}

/// El fondo desenfocado que rodea a una pieza.
fn hazed(rect: Rect) -> Rect {
    Rect {
        x: rect.x - HAZE_PAD,
        y: rect.y - HAZE_PAD,
        width: rect.width + 2.0 * HAZE_PAD,
        height: rect.height + 2.0 * HAZE_PAD,
    }
}

/// `pose` es cómo va el panel a medio aparecer: las piezas suben; el desenfoque de detrás solo
/// se funde. `frame.unfold` es cómo va entre enseñar sus controles y enseñar un detalle.
pub fn render(frame: &Frame, scene: &mut Scene, pose: Pose) -> Div {
    let Frame {
        shell,
        tokens,
        layout,
        unfold,
        still,
        ..
    } = *frame;
    let sheet = |height: f32| Shape {
        rect: Rect {
            height,
            ..layout.panel
        },
        radius: SHEET_RADIUS,
    };
    let showing = unfold.detail();
    // El fondo desenfocado no es una pieza: va detrás, sin sombra ni canto, y no se mueve. Cuando
    // cambia lo que rodea, el nuevo releva al anterior sin dejar hueco.
    let mut hazes = vec![(layout.haze, 1.0)];
    if showing.is_some() {
        let relay = unfold.haze();
        let whole = hazed(sheet(unfold.wanted_height()).rect);
        hazes = vec![(layout.haze, relay.old)];
        match unfold.haze_growing() {
            Some((from, growing)) => {
                hazes.push((hazed(sheet(from).rect), relay.new * growing.old));
                hazes.push((whole, relay.new * growing.new));
            }
            None => hazes.push((whole, relay.new)),
        }
    }
    let hazes: Vec<_> = hazes
        .into_iter()
        .filter(|(_, opacity)| *opacity > 0.0)
        .enumerate()
        .map(|(index, (rect, opacity))| {
            img(scene.haze(tokens, rect))
                .absolute()
                .left(px(rect.x))
                .top(px(rect.y))
                .w(px(rect.width))
                .h(px(rect.height))
                .opacity(opacity * pose.opacity)
                .debug_selector(move || match index {
                    0 => "haze".to_string(),
                    index => format!("haze-{index}"),
                })
        })
        .collect();
    let mut pieces = div()
        .absolute()
        .left_0()
        .top(px(pose.rise))
        .size_full()
        .opacity(pose.opacity);
    if unfold.tiles() > 0.0 {
        let glasses = scene.tiles(tokens, layout);
        let live = shell.detail().is_none();
        pieces = pieces.child(tiles::render(frame, &glasses, live).opacity(unfold.tiles()));
    }
    if let Some(detail) = showing {
        let (slot, tile) = layout
            .controls
            .into_iter()
            .find(|(slot, _)| slot.control == detail.control())
            .unwrap_or(layout.controls[0]);
        let tile = Shape {
            rect: tile,
            radius: slot.radius(),
        };
        // Quien pide menos movimiento no ve crecer la pieza: aparece ya en su sitio.
        let at = |open: f32, height: f32| match still {
            true => sheet(height),
            false => tile.toward(sheet(height), open),
        };
        // La pieza va en px enteros de la pantalla y su cristal se fabrica en cada fotograma
        // justo de ese tamaño: fabricarlo solo de vez en cuando y estirarlo se ve a saltos.
        let now = at(unfold.open(), unfold.height()).snapped(scene.scale());
        let image = scene.growing(tokens, now, sheet(unfold.wanted_height()));
        let pinned = detail_place(shell, layout, detail).pinned;
        let lead = glass(now.rect, now.radius, image, tokens.shadow)
            .id("detail")
            .debug_selector(|| "detail".to_string())
            // Pulsar en el detalle no es pulsar fuera del panel, ni en lo que tape.
            .occlude()
            .opacity(unfold.lead());
        // El contenido ya está en su sitio final: la pieza, al crecer, lo va destapando.
        let content = div()
            .absolute()
            .left(px(now.rect.x))
            .top(px(now.rect.y))
            .w(px(now.rect.width))
            .h(px(now.rect.height))
            .overflow_hidden()
            .opacity(unfold.content())
            .child(
                div()
                    .absolute()
                    .left(px(layout.panel.x - now.rect.x))
                    .top(px(layout.panel.y - now.rect.y))
                    .w(px(layout.panel.width))
                    .h(px(unfold.height()))
                    .child(detail::render(frame, detail, unfold.height(), pinned)),
            );
        pieces = pieces.child(lead).child(content);
    }
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .children(hazes)
        .child(pieces)
}
