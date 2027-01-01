//! La superficie de lo que cuelga de la barra: el panel de control, el menú del sistema, la vista
//! de los espacios de trabajo y el centro de notificaciones. También lleva lo que asoma sin abrir
//! nada: los avisos, bajo la barra, y el volumen cuando cambia, abajo.
//!
//! Está siempre puesta, vacía y sin atender al ratón. Así abrir un panel no es crear una capa:
//! aparece al momento y con nuestro movimiento, no con el del compositor. No coge el teclado.

use std::sync::Arc;
use std::time::Instant;

use gpui::{
    App, Bounds, Context, DispatchPhase, Entity, MouseButton, MouseDownEvent, MouseMoveEvent,
    Pixels, Subscription, Window, canvas, div, point, prelude::*, px, retain_all,
};
use image::RgbImage;

use crate::domain::detail::Detail;
use crate::domain::layout::row_height;
use crate::domain::layout::{self, Rect};
use crate::domain::motion::{Cadence, Levels, Pose, Presence};
use crate::domain::notifications::{Center, Row, Stack};
use crate::domain::theme;
use crate::domain::unfold::Unfold;
use crate::ui::panels::{self, Frame, Knob};
use crate::ui::shared::pointer;
use crate::ui::shared::scene::Scene;
use crate::ui::shell::{Hold, MotionProbe, Panel, Shell};
use crate::ui::{FONT, control_center, hud, notifications};

use super::reach::{Reach, around, body};

#[cfg(test)]
mod probes;

/// Lo que cuelga de la barra en esta superficie. El buscador va en la suya.
const HANGING: [Panel; 5] = [
    Panel::SystemMenu,
    Panel::Workspaces,
    Panel::Monitor,
    Panel::ControlCenter,
    Panel::Notifications,
];
/// Con qué reloj avanza lo que aparece y desaparece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pace {
    /// El de verdad: cada fotograma avanza lo que pasó desde el anterior.
    Clock,
    /// Cada fotograma avanza estos segundos: las capturas y las pruebas no tienen reloj.
    Fixed(f32),
    /// Sin movimiento: todo aparece y desaparece de golpe.
    Still,
}

pub struct HangingView {
    shell: Entity<Shell>,
    /// Tamaño de la pantalla y dónde cae en ella la esquina de esta superficie, en px lógicos.
    stage: (f32, f32),
    origin: (f32, f32),
    /// Lo que había en pantalla al abrir: es lo que se ve a través del cristal.
    behind: Option<Arc<RgbImage>>,
    scene: Option<Scene>,
    presence: [Presence; HANGING.len()],
    /// El panel que había abierto en el fotograma anterior.
    last_open: Option<Panel>,
    /// Cómo va el panel de control entre sus controles y el detalle de uno.
    unfold: Unfold,
    /// Los avisos que asoman bajo la barra y las tarjetas del centro, cada uno donde va ahora.
    banners: Stack,
    cards: Stack<Row>,
    /// Los interruptores, los discos y el tirador del volumen, a medio cambiar.
    levels: Levels<Knob>,
    /// El volumen que asoma al cambiar, a medio aparecer.
    hud: Presence,
    /// Cuándo se pintó el último fotograma de un movimiento en marcha.
    last_frame: Option<Instant>,
    /// El ritmo del movimiento en marcha, y dónde queda apuntado cuando acaba.
    cadence: Cadence,
    probe: MotionProbe,
    reach: Option<Reach>,
    /// El puntero está sobre la superficie.
    inside: bool,
    pace: Pace,
    _observe: Subscription,
}

impl HangingView {
    pub fn new(
        shell: Entity<Shell>,
        stage: (f32, f32),
        origin: (f32, f32),
        pace: Pace,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let observe = cx.observe(&shell, |_, _, cx| cx.notify());
        let probe = shell.read(cx).motion_probe();
        Self {
            shell,
            stage,
            origin,
            behind: None,
            scene: None,
            presence: [Presence::GONE; HANGING.len()],
            last_open: None,
            unfold: Unfold::CONTROLS,
            banners: notifications::stack(),
            cards: notifications::rows(),
            levels: Levels::default(),
            hud: Presence::GONE,
            last_frame: None,
            cadence: Cadence::default(),
            probe,
            reach: None,
            inside: false,
            pace,
            _observe: observe,
        }
    }

    /// Lo que hay en pantalla, recién capturado: con ello se fabrica el cristal de lo que se
    /// abra.
    pub fn show(&mut self, behind: Arc<RgbImage>, cx: &mut Context<Self>) {
        self.behind = Some(behind);
        cx.notify();
    }

    /// El puntero entra en la superficie o sale de ella. Solo atiende alrededor del panel
    /// abierto, así que estar sobre ella es estar sobre el panel.
    fn pointer(&mut self, inside: bool, cx: &mut Context<Self>) {
        if self.inside == inside {
            return;
        }
        self.inside = inside;
        self.shell.update(cx, |shell, cx| shell.linger(inside, cx));
    }

    /// Avanza lo que aparece y desaparece hasta este fotograma: los paneles, el de control hacia
    /// el detalle `detail` (con el alto de su pieza) o hacia sus controles, los avisos de
    /// `center`, que en el centro van en los renglones `rows`, los controles `knobs` hacia donde
    /// están y el volumen que asoma, si `hud`. Dice si algo se mueve aún.
    fn advance(
        &mut self,
        open: Option<Panel>,
        detail: Option<(Detail, f32)>,
        (center, rows): (&Center, &[Row]),
        knobs: &[(Knob, f32)],
        hud: bool,
    ) -> bool {
        let now = Instant::now();
        let seconds = match (self.pace, self.last_frame) {
            // El primer fotograma de un movimiento lo empieza: aún no ha pasado tiempo.
            (_, None) => 0.0,
            (Pace::Fixed(step), Some(_)) => step,
            (_, Some(last)) => now.duration_since(last).as_secs_f32(),
        };
        let ready = self.behind.is_some();
        let presence = self.presence;
        let gone = |panel: Panel| {
            HANGING
                .iter()
                .zip(&presence)
                .any(|(hanging, presence)| *hanging == panel && presence.is_gone())
        };
        // Con el panel de control cerrado no hay transición que ver: se abre ya con lo que toque.
        if self.pace == Pace::Still || gone(Panel::ControlCenter) {
            self.unfold.settle(detail);
        } else {
            self.unfold.advance(detail, seconds);
        }
        // Sin lo de detrás no hay cristal: los avisos esperan a tenerlo para asomar.
        let step = (self.pace != Pace::Still).then_some(seconds);
        let showing = if ready { center.banners() } else { &[] };
        self.banners.advance(showing, notifications::height, step);
        if open == Some(Panel::Notifications) || !gone(Panel::Notifications) {
            // El centro aparece entero: sus tarjetas no entran una a una. Las que lleguen o se
            // quiten con él abierto, sí.
            let step = step.filter(|_| !gone(Panel::Notifications));
            self.cards.advance(rows, row_height, step);
        } else {
            self.cards = notifications::rows();
        }
        self.levels.advance(knobs, step);
        // El volumen que asoma espera al cristal, como los avisos.
        match step {
            Some(seconds) => self.hud.advance(ready && hud, seconds),
            None => self.hud.settle(ready && hud),
        }
        let mut moving = !self.unfold.is_resting()
            || !self.banners.is_resting()
            || !self.cards.is_resting()
            || !self.levels.is_resting()
            || !self.hud.is_resting();
        // Con un panel ya abierto, el de al lado lo releva de golpe, como entre los menús de una
        // barra: quien recorre la barra con el puntero no espera a cada uno.
        let relay = matches!((self.last_open, open), (Some(was), Some(now)) if was != now);
        self.last_open = open;
        for (panel, presence) in HANGING.iter().zip(&mut self.presence) {
            let wanted = ready && open == Some(*panel);
            if self.pace == Pace::Still || relay {
                presence.settle(wanted);
            } else {
                presence.advance(wanted, seconds);
            }
            moving |= !presence.is_resting();
        }
        // Cada fotograma de un movimiento cuenta para su ritmo, también el último.
        if moving || self.last_frame.is_some() {
            self.cadence.frame(seconds);
        }
        self.last_frame = moving.then_some(now);
        moving
    }

    /// Apunta lo que costó preparar este fotograma, que empezó en `started`. Si con él acaba el
    /// movimiento, deja su ritmo donde se pregunta por él.
    fn tally(&mut self, moving: bool, started: Instant) {
        if self.cadence.frames == 0 {
            return;
        }
        self.cadence.spent(started.elapsed().as_secs_f32());
        if !moving {
            self.probe.set(Some(std::mem::take(&mut self.cadence)));
        }
    }

    /// Dice al compositor qué parte atiende al ratón, si cambió.
    fn reach(&mut self, reach: Reach, window: &Window) {
        if self.reach.as_ref() == Some(&reach) {
            return;
        }
        match &reach {
            Reach::Nothing => window.set_input_region(Some(&[])),
            Reach::Around(rects) => {
                let rects: Vec<_> = rects.iter().map(|rect| self.local(*rect)).collect();
                window.set_input_region(Some(&rects));
            }
            Reach::Everything => window.set_input_region(None),
        }
        self.reach = Some(reach);
    }

    /// Un rectángulo de la pantalla, en px de esta superficie.
    fn local(&self, rect: Rect) -> Bounds<Pixels> {
        Bounds::from_corners(
            point(px(rect.x - self.origin.0), px(rect.y - self.origin.1)),
            point(
                px(rect.right() - self.origin.0),
                px(rect.bottom() - self.origin.1),
            ),
        )
    }
}

impl Render for HangingView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let started = Instant::now();
        let shell = self.shell.read(cx);
        let layout = layout::layout(self.stage.0, self.stage.1);
        let open = HANGING.into_iter().find(|panel| shell.is_open(*panel));
        let center = shell.center();
        let knobs = panels::knobs(shell, open, cx.has_active_drag());
        let detail = control_center::wanted(shell, &layout);
        let rows = shell.center_rows();
        let moving = self.advance(open, detail, (center, &rows), &knobs, shell.hud_shown());
        if moving {
            window.request_animation_frame();
        }
        // Los avisos que asoman atienden al ratón estén o no abiertos los paneles.
        let mut reached = notifications::banner_rects(&self.banners, &layout);
        let reach = match (open, shell.hold()) {
            (Some(_), Some(Hold::Pinned)) => Reach::Everything,
            (Some(panel), Some(Hold::Hover)) => {
                reached.push(around(body(panel, shell, &layout), self.origin.1));
                Reach::Around(reached)
            }
            _ if reached.is_empty() => Reach::Nothing,
            _ => Reach::Around(reached),
        };
        self.reach(reach, window);
        let view = cx.entity().downgrade();
        // Dónde anda el puntero se mira en la ventana entera: las piezas se tapan unas a otras
        // y cada una solo sabría de sí misma.
        let sensor = canvas(|_, _, _| (), {
            let view = view.clone();
            move |_, _, window, _| {
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    // Al salir se le dice a GPUI que el puntero no está: eso no es entrar.
                    if phase == DispatchPhase::Capture && event.position != pointer::NOWHERE {
                        // Si la vista ya no existe no hay a quién contárselo.
                        view.update(cx, |view, cx| view.pointer(true, cx)).ok();
                    }
                });
            }
        })
        .absolute()
        .size_full();
        let left = pointer::on_leave(move |_, cx| {
            // Si la vista ya no existe no hay a quién contárselo.
            view.update(cx, |view, cx| view.pointer(false, cx)).ok();
        });
        let closes = || {
            let handle = self.shell.clone();
            move |_: &MouseDownEvent, _: &mut Window, cx: &mut App| {
                handle.update(cx, |shell, cx| shell.close_panels(cx));
            }
        };
        let root = div()
            .id("hanging")
            .on_mouse_down(MouseButton::Left, closes())
            .on_mouse_down(MouseButton::Right, closes())
            .size_full()
            .relative()
            .overflow_hidden()
            .font_family(FONT)
            .child(sensor)
            .child(left);
        let showing: Vec<Panel> = HANGING
            .into_iter()
            .zip(&self.presence)
            .filter(|(_, presence)| !presence.is_gone())
            .map(|(panel, _)| panel)
            .collect();
        let anything = !showing.is_empty() || !self.banners.is_empty() || !self.hud.is_gone();
        let Some(behind) = self.behind.clone().filter(|_| anything) else {
            // Nada a la vista ni por venir: se sueltan el cristal y lo que se capturó para
            // fabricarlo.
            if open.is_none() && !shell.peeks() {
                self.behind = None;
                self.inside = false;
                if let Some(scene) = self.scene.take() {
                    scene.release(window);
                }
            }
            self.tally(moving, started);
            return root;
        };
        let state = shell.state();
        let tokens = theme::tokens(state.settings.theme, state.appearance);
        let scale = window.scale_factor();
        let scene = Scene::ensure(&mut self.scene, &behind, self.stage, scale, window);
        scene.sweep_windows(shell.previews(), window);
        if self.unfold.is_resting() {
            scene.forget_growing(window);
        }
        let still = cx.reduce_motion();
        let presence = self.presence;
        let pose = |panel: Panel| {
            HANGING
                .iter()
                .zip(&presence)
                .find(|(hanging, _)| **hanging == panel)
                .map_or(Pose::SHOWN, |(_, presence)| {
                    Pose::of(presence.get(), still).snapped(scale)
                })
        };
        let frame = Frame {
            shell,
            handle: &self.shell,
            tokens: &tokens,
            layout: &layout,
            origin_x: self.origin.0,
            unfold: self.unfold,
            still,
            cards: &self.cards,
            levels: &self.levels,
        };
        let mut pieces = panels::compose(&frame, scene, &showing, pose);
        // Los avisos que asoman van por delante de todo.
        pieces.extend(notifications::banners(&frame, scene, &self.banners));
        if !self.hud.is_gone() {
            // El volumen asoma abajo, con la misma pose que un panel que se abre.
            let peek = Pose::of(self.hud.get(), still).snapped(scale);
            pieces.push(hud::render(&frame, scene, peek));
        }
        self.tally(moving, started);
        root.child(
            // Las piezas se colocan en px de pantalla: se desplazan lo que la superficie. Las
            // carátulas que carguen se sueltan cuando no queda ninguna a la vista.
            div()
                .image_cache(retain_all("panel-images"))
                .absolute()
                .left(px(-self.origin.0))
                .top(px(-self.origin.1))
                .w(px(self.stage.0))
                .h(px(self.stage.1))
                .children(pieces),
        )
    }
}
