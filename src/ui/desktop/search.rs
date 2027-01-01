//! La superficie del buscador: cubre la pantalla bajo la barra mientras está abierto. Recoge el
//! teclado y lo cierra al pulsar fuera de él.
//!
//! Se pone en cuanto se pide el buscador, antes de saber qué hay en pantalla: sin eso no se puede
//! pintar su cristal, pero las teclas ya son suyas. Lo que se escriba hasta entonces está en el
//! campo cuando se pinta.

use std::sync::Arc;

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, KeyDownEvent, Keystroke, MouseButton,
    MouseDownEvent, Subscription, Window, div, prelude::*, px, retain_all,
};
use image::RgbImage;

use crate::domain::layout;
use crate::domain::motion::Levels;
use crate::domain::motion::Pose;
use crate::domain::theme;
use crate::domain::unfold::Unfold;
use crate::ui::FONT;
use crate::ui::notifications;
use crate::ui::panels::{self, Frame};
use crate::ui::shared::pointer;
use crate::ui::shared::scene::Scene;
use crate::ui::shell::{Panel, Shell};

pub struct SearchView {
    shell: Entity<Shell>,
    /// Lo que había en pantalla al abrir: es lo que se ve a través del cristal. `None`: aún no
    /// se sabe, y no se pinta nada.
    behind: Option<Arc<RgbImage>>,
    /// Tamaño de la pantalla y dónde cae en ella la esquina de esta superficie, en px lógicos.
    stage: (f32, f32),
    origin: (f32, f32),
    scene: Option<Scene>,
    focus_handle: FocusHandle,
    _observe: Subscription,
}

impl SearchView {
    pub fn new(
        shell: Entity<Shell>,
        behind: Option<Arc<RgbImage>>,
        stage: (f32, f32),
        origin: (f32, f32),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        let observe = cx.observe(&shell, |_, _, cx| cx.notify());
        Self {
            shell,
            behind,
            stage,
            origin,
            scene: None,
            focus_handle,
            _observe: observe,
        }
    }

    /// Lo que hay en pantalla, recién capturado: con ello se fabrica el cristal del buscador.
    pub fn show(&mut self, behind: Arc<RgbImage>, cx: &mut Context<Self>) {
        self.behind = Some(behind);
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        self.shell
            .update(cx, |shell, cx| match keystroke.key.as_str() {
                "escape" => shell.close_panels(cx),
                "enter" => shell.open_selected(cx),
                "up" => shell.select(-1, cx),
                "down" => shell.select(1, cx),
                "backspace" => shell.erase(cx),
                _ => {
                    if let Some(text) = typed(keystroke) {
                        shell.type_text(text, cx);
                    }
                }
            });
    }
}

/// El texto que escribe una pulsación, si escribe alguno.
fn typed(keystroke: &Keystroke) -> Option<&str> {
    let modifiers = keystroke.modifiers;
    if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function {
        return None;
    }
    keystroke
        .key_char
        .as_deref()
        .filter(|text| !text.is_empty() && !text.chars().any(char::is_control))
}

impl Focusable for SearchView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for SearchView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shell = self.shell.read(cx);
        let pieces = if let Some(behind) = &self.behind {
            let state = shell.state();
            let tokens = theme::tokens(state.settings.theme, state.appearance);
            let layout = layout::layout(self.stage.0, self.stage.1);
            let scale = window.scale_factor();
            let scene = Scene::ensure(&mut self.scene, behind, self.stage, scale, window);
            // Esta superficie solo lleva el buscador.
            let cards = notifications::rows();
            let levels = Levels::default();
            let frame = Frame {
                shell,
                handle: &self.shell,
                tokens: &tokens,
                layout: &layout,
                origin_x: self.origin.0,
                unfold: Unfold::CONTROLS,
                still: false,
                cards: &cards,
                levels: &levels,
            };
            // Se abre con el teclado: aparece de golpe, sin movimiento que haga esperar a quien
            // ya está escribiendo.
            let open: &[Panel] = if shell.is_open(Panel::Spotlight) {
                &[Panel::Spotlight]
            } else {
                &[]
            };
            panels::compose(&frame, scene, open, |_| Pose::SHOWN)
        } else {
            // Sin saber qué hay detrás no hay cristal que pintar: la superficie está, vacía, y
            // ya atiende al teclado.
            Vec::new()
        };
        let closes = || {
            let handle = self.shell.clone();
            move |_: &MouseDownEvent, _: &mut Window, cx: &mut App| {
                handle.update(cx, |shell, cx| shell.close_panels(cx));
            }
        };
        div()
            // Los iconos de aplicación se sueltan al cerrar la superficie.
            .image_cache(retain_all("search-images"))
            .id("search")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(MouseButton::Left, closes())
            .on_mouse_down(MouseButton::Right, closes())
            .size_full()
            .relative()
            .overflow_hidden()
            .font_family(FONT)
            .child(pointer::on_leave(|_, _| ()))
            .child(
                // Las piezas se colocan en px de pantalla: se desplazan lo que la superficie.
                div()
                    .absolute()
                    .left(px(-self.origin.0))
                    .top(px(-self.origin.1))
                    .w(px(self.stage.0))
                    .h(px(self.stage.1))
                    .children(pieces),
            )
    }
}
