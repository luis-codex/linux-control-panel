//! Cambiar de espacio de trabajo desde la barra o desde la vista de los espacios.

use gpui::{AppContext as _, Context};

use super::state::{self, Signal};
use super::{Mode, Shell, ShellEvent};
use crate::domain::panels::Panel;

impl Shell {
    /// Pone en pantalla el espacio `id`. El indicador lo marca ya, sin esperar al escritorio; si
    /// este no lo hace, al leerlo vuelve a marcar el que haya de verdad.
    pub fn switch_workspace(&mut self, id: u32, cx: &mut Context<Self>) {
        // Elegido el espacio, su vista ya cumplió.
        self.dismiss(Panel::Workspaces, cx);
        if self.state.workspaces.is_active(id) {
            return;
        }
        self.state.workspaces = self.state.workspaces.clone().switched_to(id);
        self.pictures.overtake();
        self.space_changed(cx);
        let services = self.services.clone();
        cx.spawn(async move |this, cx| {
            let (done, news) = cx
                .background_spawn(async move {
                    let done = services.workspaces.switch(id);
                    (done, state::read(&services, Signal::Workspaces))
                })
                .await;
            // Si el escritorio ya se cerró no queda nada que poner al día.
            this.update(cx, |shell, cx| {
                if let Err(error) = done {
                    eprintln!("linux-control-panel: {error}");
                }
                shell.learn(Signal::Workspaces, news, cx);
            })
            .ok();
        })
        .detach();
    }

    /// En pantalla hay otro espacio: lo que colgaba de la barra se fabricó con lo que se veía en
    /// el anterior, y ya no vale.
    pub(super) fn space_changed(&mut self, cx: &mut Context<Self>) {
        if self.mode == Mode::Desktop {
            self.close_panels(cx);
            // Los avisos que asomaban también: su cristal era de lo que se veía antes. Siguen en
            // el centro.
            self.retreat_banners(cx);
        }
        cx.emit(ShellEvent::SpaceChanged);
        cx.notify();
    }
}
