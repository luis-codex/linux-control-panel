//! Abrir y cerrar lo que cuelga de la barra: con un clic, con una orden de fuera o con solo
//! dejar el puntero encima. Las reglas están en `domain::panels`; aquí se ponen las esperas.

use std::cell::Cell;
use std::rc::Rc;

use gpui::Context;

use super::state::Signal;
use super::{Mode, Shell, ShellEvent};
use crate::domain::layout::Control;
use crate::domain::motion::Cadence;
use crate::domain::panels::{DWELL, GRACE, Hang, Hold, Panel, Source, Wait};
use crate::domain::voice::Kind;

/// Donde la superficie de los paneles deja apuntado cómo fue su último movimiento. Es un papel
/// compartido y no un aviso: apuntarlo no repinta nada.
pub type MotionProbe = Rc<Cell<Option<Cadence>>>;

impl Shell {
    /// Dónde apuntar cómo fue un movimiento de lo que cuelga de la barra.
    pub fn motion_probe(&self) -> MotionProbe {
        self.motion.clone()
    }

    /// Cómo fue el último movimiento que se pintó entero, si ya hubo alguno.
    pub fn motion(&self) -> Option<Cadence> {
        self.motion.get()
    }

    /// Por qué sigue abierto el panel: de eso depende qué parte de la pantalla atiende al ratón.
    pub fn hold(&self) -> Option<Hold> {
        self.hang.hold()
    }

    /// Abre `panel`, o lo cierra si ya estaba abierto. Es lo que piden las órdenes de fuera.
    pub fn toggle_panel(&mut self, panel: Panel, cx: &mut Context<Self>) {
        // Sin el monitor en la barra no hay de dónde colgar su pieza, ni quien mire el equipo.
        if panel == Panel::Monitor && !self.shows_monitor() {
            return;
        }
        // Pedido así, el panel de control se abre con sus controles, no con el último detalle.
        if panel == Panel::ControlCenter && !self.is_open(panel) {
            self.detail = None;
        }
        if self.mode == Mode::Demo {
            let was_open = self.is_open(panel);
            self.open.retain(|open| *open != panel);
            if panel == Panel::Notifications {
                self.fold_groups();
            }
            if !was_open {
                self.open.push(panel);
                self.trouble = None;
            }
            cx.emit(ShellEvent::PanelsChanged);
            cx.notify();
            return;
        }
        self.hang(|hang| hang.toggle(panel), cx);
    }

    /// Se pulsa el elemento de la barra de `panel`.
    pub fn press(&mut self, panel: Panel, cx: &mut Context<Self>) {
        if self.mode == Mode::Demo {
            self.toggle_panel(panel, cx);
            return;
        }
        self.hang(|hang| hang.press(panel), cx);
    }

    /// El puntero se posa en `source`, un elemento de la barra que abre `panel`, o sale de él.
    pub fn aim(&mut self, source: Source, panel: Panel, over: bool, cx: &mut Context<Self>) {
        // En la demostración todo está ya a la vista.
        if self.mode == Mode::Demo {
            return;
        }
        let wait = self.hang(
            |hang| {
                if over {
                    hang.aim(source, panel)
                } else {
                    hang.leave(source)
                }
            },
            cx,
        );
        // La vista de los espacios puede abrirse enseguida: las imágenes de sus ventanas se
        // piden ya, para que estén cuando lo haga.
        if panel == Panel::Workspaces {
            self.pictures.fresh = wait == Wait::Dwell && over;
            if self.pictures.fresh {
                self.refresh_previews(cx);
            }
        }
    }

    /// El puntero entra en el panel abierto o sale de él.
    pub fn linger(&mut self, inside: bool, cx: &mut Context<Self>) {
        if self.mode == Mode::Demo {
            return;
        }
        self.hang(|hang| hang.inside(inside), cx);
    }

    /// `panel` ya hizo lo que ofrecía: se cierra, y con el puntero aún en su elemento de la barra
    /// no se abre solo.
    pub fn dismiss(&mut self, panel: Panel, cx: &mut Context<Self>) {
        // En la demostración todo sigue a la vista.
        if self.mode == Mode::Demo {
            return;
        }
        self.hang(|hang| hang.dismiss(panel), cx);
    }

    pub fn close_panels(&mut self, cx: &mut Context<Self>) {
        if self.mode == Mode::Demo {
            if !self.open.is_empty() {
                self.open.clear();
                self.fold_groups();
                cx.emit(ShellEvent::PanelsChanged);
                cx.notify();
            }
            return;
        }
        self.hang(Hang::close, cx);
    }

    /// Aplica un cambio a lo que cuelga de la barra y pone en marcha la espera que pida, que es
    /// lo que devuelve.
    fn hang(&mut self, change: impl FnOnce(&mut Hang) -> Wait, cx: &mut Context<Self>) -> Wait {
        let before = self.hang;
        let wait = change(&mut self.hang);
        self.settle(before, cx);
        let delay = match wait {
            Wait::Keep => return wait,
            Wait::Cancel => {
                self.waiting = None;
                // Las imágenes pedidas al apuntar eran para la vista que iba a abrirse. Si ya no
                // va a hacerlo, no sirven para la que se abra otro día.
                self.pictures.fresh = false;
                return wait;
            }
            Wait::Dwell => DWELL,
            Wait::Grace => GRACE,
        };
        if wait == Wait::Dwell {
            cx.emit(ShellEvent::Aimed);
        }
        self.waiting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            // Si el escritorio ya se cerró no queda nada que abrir ni que cerrar.
            this.update(cx, |shell, cx| {
                let before = shell.hang;
                if shell.hang.elapsed(wait) {
                    shell.settle(before, cx);
                }
            })
            .ok();
        }));
        wait
    }

    /// Pone al día lo abierto después de un cambio en lo que cuelga de la barra.
    fn settle(&mut self, before: Hang, cx: &mut Context<Self>) {
        let (was, now) = (before.open(), self.hang.open());
        if was == now {
            if before.hold() != self.hang.hold() {
                cx.notify();
            }
            return;
        }
        self.open = now.into_iter().collect();
        if now != Some(Panel::Notifications) {
            self.fold_groups();
        }
        // Una orden de apagar a medias no sobrevive al menú que la enseñaba.
        self.armed = None;
        self.disarm = None;
        if now != Some(Panel::ControlCenter) {
            // Sin el detalle a la vista no hay quien mire el resultado de buscar redes.
            self.scan = None;
        }
        // El fallo de un control se dice en su pieza mientras el panel de control sigue a la
        // vista. El de una captura llega con el panel ya quitado de en medio, y el de algo
        // pedido a Hex puede: tarda en contestar, y se le pide también desde la barra. Esos
        // esperan a la próxima vez que se abra.
        let waits = self
            .trouble
            .is_some_and(|control| control == Control::Capture || Kind::of(control).is_some());
        if was == Some(Panel::ControlCenter) || (now.is_some() && !waits) {
            self.trouble = None;
        }
        if let Some(panel) = now {
            if panel == Panel::ControlCenter {
                self.detail_notice = None;
                self.others = false;
                self.load_detail(cx);
                // Con su deslizador a la vista, el volumen ya no tiene que asomar.
                self.hide_hud(cx);
            }
            if panel == Panel::Spotlight {
                self.query.clear();
                self.search();
                // Lo instalado desde la última vez también tiene que salir.
                self.reread(Signal::Apps, cx);
            }
            if panel == Panel::Workspaces {
                // Las ventanas se mueven y cambian sin avisar: la vista las enseña donde están
                // y como están ahora. Si se acaban de pedir al apuntar, valen esas.
                if !std::mem::take(&mut self.pictures.fresh) {
                    self.refresh_previews(cx);
                }
            }
            if panel == Panel::Notifications {
                // Lo que asomaba bajo la barra ya está en el centro.
                self.retreat_banners(cx);
            }
        }
        cx.emit(ShellEvent::PanelsChanged);
        cx.notify();
    }
}
