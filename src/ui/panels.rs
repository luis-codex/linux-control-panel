//! Los paneles compuestos, en px de pantalla. Los pintan la superficie que cuelga de la barra, la
//! del buscador y la ventana de demostración.

use std::hash::{DefaultHasher, Hash, Hasher};

use gpui::{AnyElement, Entity, div, prelude::*, px};

use crate::domain::layout::{Control, Layout, MENU_RADIUS, MONITOR_RADIUS, SHEET_RADIUS};
use crate::domain::motion::{Levels, Pose, level};
use crate::domain::notifications::{Row, Stack};
use crate::domain::theme::Tokens;
use crate::domain::unfold::Unfold;
use crate::ui::shared::scene::Scene;
use crate::ui::shell::{Panel, Shell};
use crate::ui::{control_center, hud, monitor, notifications, spaces, spotlight, system_menu};

/// Un control de los paneles que cambia con movimiento.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Knob {
    /// El interruptor de un control: el mismo en su pieza y en su detalle.
    Control(Control),
    /// El disco de un renglón del detalle, por lo que identifica al renglón: si la lista cambia
    /// de orden, cada disco sigue al suyo.
    Row(u64),
    /// El tirador del volumen.
    Loudness,
}

impl Knob {
    pub fn row(id: &str) -> Self {
        let mut hasher = DefaultHasher::new();
        id.hash(&mut hasher);
        Self::Row(hasher.finish())
    }
}

/// Los controles de `open` que cambian con movimiento, cada uno con dónde está. Mientras se
/// arrastra (`dragging`), el tirador del volumen no está entre ellos: va con el puntero.
pub fn knobs(shell: &Shell, open: Option<Panel>, dragging: bool) -> Vec<(Knob, f32)> {
    let mut knobs = match open {
        Some(Panel::ControlCenter) => control_center::knobs(shell, dragging),
        _ => Vec::new(),
    };
    // El volumen que asoma al cambiar lleva la misma pista: lo que tiene lleno va con el
    // mismo tirador. Arrastrado no hay muelle que valga, tampoco aquí.
    let follows = shell.hud_shown() && !dragging;
    if follows && !knobs.iter().any(|(knob, _)| *knob == Knob::Loudness) {
        knobs.push((Knob::Loudness, shell.state().sound.audible()));
    }
    knobs
}

/// Lo que hace falta para pintar paneles en una ventana.
pub struct Frame<'a> {
    pub shell: &'a Shell,
    pub handle: &'a Entity<Shell>,
    pub tokens: &'a Tokens,
    pub layout: &'a Layout,
    /// Dónde cae en la pantalla el borde izquierdo de la ventana.
    pub origin_x: f32,
    /// Cómo va el panel de control entre enseñar sus controles y enseñar un detalle.
    pub unfold: Unfold,
    /// Se pidió menos movimiento: las piezas no cambian de sitio ni de tamaño, solo se funden.
    pub still: bool,
    /// Los renglones del centro de notificaciones, cada uno donde va ahora.
    pub cards: &'a Stack<Row>,
    /// Los interruptores, los discos de los renglones y el tirador del volumen, por donde van.
    pub levels: &'a Levels<Knob>,
}

impl Frame<'_> {
    /// Cuánto pintar de encendido `knob`, que está `on`: de 0 a 1.
    pub fn level(&self, knob: Knob, on: bool) -> f32 {
        self.levels.get(knob, level(on))
    }
}

/// Los paneles abiertos, ya en su sitio.
pub fn render(
    shell: &Shell,
    handle: &Entity<Shell>,
    tokens: &Tokens,
    layout: &Layout,
    scene: &mut Scene,
    origin_x: f32,
) -> Vec<AnyElement> {
    // Aquí no hay transiciones: el detalle abierto se ve ya entero, y los avisos, en su sitio.
    let cards = notifications::settled_rows(&shell.center_rows());
    let levels = Levels::default();
    let frame = Frame {
        shell,
        handle,
        tokens,
        layout,
        origin_x,
        unfold: Unfold::settled(control_center::wanted(shell, layout)),
        still: false,
        cards: &cards,
        levels: &levels,
    };
    let mut pieces = compose(&frame, scene, shell.open_panels(), |_| Pose::SHOWN);
    let banners = notifications::settled(shell.center().banners());
    pieces.extend(notifications::banners(&frame, scene, &banners));
    if shell.hud_shown() {
        pieces.push(hud::render(&frame, scene, Pose::SHOWN));
    }
    pieces
}

/// Esos paneles, cada uno como diga `pose`: a medio aparecer van algo más abajo y a medio
/// fundir.
pub fn compose(
    frame: &Frame,
    scene: &mut Scene,
    panels: &[Panel],
    pose: impl Fn(Panel) -> Pose,
) -> Vec<AnyElement> {
    let Frame {
        shell,
        handle,
        tokens,
        layout,
        ..
    } = *frame;
    panels
        .iter()
        .map(|panel| {
            let pose = pose(*panel);
            match panel {
                Panel::ControlCenter => {
                    control_center::render(frame, scene, pose).into_any_element()
                }
                Panel::Spotlight => {
                    let rect = layout.spotlight(shell.hits().len());
                    let image = scene.sheet(tokens, rect, SHEET_RADIUS);
                    posed(spotlight::render(shell, handle, tokens, rect, image), pose)
                }
                Panel::SystemMenu => {
                    let rect = layout.menu(&system_menu::lines(shell));
                    let image = scene.sheet(tokens, rect, MENU_RADIUS);
                    posed(
                        system_menu::render(shell, handle, tokens, rect, image),
                        pose,
                    )
                }
                Panel::Notifications => {
                    notifications::center(frame, scene, pose).into_any_element()
                }
                Panel::Workspaces => {
                    posed(spaces::render(shell, handle, tokens, layout, scene), pose)
                }
                Panel::Monitor => {
                    let rect = monitor::body(shell, layout);
                    let image = scene.sheet(tokens, rect, MONITOR_RADIUS);
                    posed(monitor::render(shell, tokens, rect, image), pose)
                }
            }
        })
        .collect()
}

/// Una pieza entera a medio aparecer.
fn posed(piece: impl IntoElement, pose: Pose) -> AnyElement {
    if pose == Pose::SHOWN {
        return piece.into_any_element();
    }
    div()
        .absolute()
        .left_0()
        .top(px(pose.rise))
        .size_full()
        .opacity(pose.opacity)
        .child(piece)
        .into_any_element()
}
