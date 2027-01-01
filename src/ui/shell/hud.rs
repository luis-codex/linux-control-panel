//! El volumen que asoma cuando cambia sin que nadie mueva su deslizador: con las teclas del
//! teclado, con una orden de fuera o desde otro programa. Se queda un momento a la vista y se va
//! solo.

use gpui::{Context, Task};

use super::state::Signal;
use super::{Panel, Shell, ShellEvent};
use crate::domain::detail::Detail;
use crate::domain::sound::{GLANCE, Nudge, SETTLING, Sound};

pub(super) struct Hud {
    shown: bool,
    /// Lo que le queda a la vista.
    stay: Option<Task<()>>,
    /// Recién arrancado, el sonido aún se está montando: hasta que esta espera acaba, lo que
    /// cambie el sistema no asoma.
    settling: Option<Task<()>>,
}

impl Hud {
    /// El del escritorio que arranca: empieza dando al sonido su tiempo para montarse.
    pub(super) fn new(cx: &mut Context<Shell>) -> Self {
        let settling = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLING).await;
            // Si el escritorio ya se cerró no queda a quién decírselo.
            this.update(cx, |shell, _| {
                // La espera es esta misma tarea, que ya acaba: se suelta sin cortarla.
                if let Some(settled) = shell.hud.settling.take() {
                    settled.detach();
                }
            })
            .ok();
        });
        Self {
            shown: false,
            stay: None,
            settling: Some(settling),
        }
    }
}

impl Shell {
    /// Si el volumen asoma.
    pub fn hud_shown(&self) -> bool {
        self.hud.shown
    }

    /// Si asoma algo sin que haya que abrirlo: un aviso o el volumen.
    pub fn peeks(&self) -> bool {
        self.hud.shown || !self.state.center.banners().is_empty()
    }

    /// Si el deslizador del volumen está a la vista en el panel de control: entonces es él
    /// quien enseña el cambio.
    fn slider_shows(&self) -> bool {
        self.is_open(Panel::ControlCenter) && matches!(self.detail, None | Some(Detail::Sound))
    }

    /// El sistema dice que el sonido ya no es `was`. Si se ve distinto, asoma; salvo recién
    /// arrancado, cuando quien lo cambia es la sesión, que lo está montando.
    pub(super) fn sound_moved(&mut self, was: Sound, cx: &mut Context<Self>) {
        if self.hud.settling.is_none() && !was.looks_like(&self.state.sound) {
            self.glance(cx);
        }
    }

    /// Un toque a las teclas del volumen, pedido desde fuera: lo cambia y lo enseña, también si
    /// ya estaba en el tope y no hay nada que cambiar.
    pub fn nudge_volume(&mut self, nudge: Nudge, cx: &mut Context<Self>) {
        match nudge {
            Nudge::Mute => self.toggle_mute(cx),
            Nudge::Up | Nudge::Down => {
                let level = self.state.sound.level.stepped(nudge == Nudge::Up);
                self.set_volume(level, cx);
            }
        }
        self.glance(cx);
    }

    /// Enseña el volumen un momento, o le alarga el que llevaba.
    fn glance(&mut self, cx: &mut Context<Self>) {
        if self.slider_shows() {
            return;
        }
        self.hud.stay = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(GLANCE).await;
            // Si el escritorio ya se cerró no queda nada que recoger.
            this.update(cx, |shell, cx| shell.hide_hud(cx)).ok();
        }));
        if self.hud.shown {
            return;
        }
        self.hud.shown = true;
        // El nombre de la salida, que pudo cambiar desde la última vez que asomó.
        self.reread(Signal::Routes, cx);
        cx.emit(ShellEvent::PeeksChanged);
        cx.notify();
    }

    /// Recoge el volumen que asoma: pasó su momento, o se abrió el panel que lleva su
    /// deslizador.
    pub(super) fn hide_hud(&mut self, cx: &mut Context<Self>) {
        // Si quien lo pide es la propia espera, ya acaba: soltarla no la corta.
        self.hud.stay = None;
        if !std::mem::take(&mut self.hud.shown) {
            return;
        }
        cx.emit(ShellEvent::PeeksChanged);
        cx.notify();
    }
}
