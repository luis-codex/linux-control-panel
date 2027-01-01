//! Los avisos de las aplicaciones: recibirlos, dejarlos asomar un momento bajo la barra y hacer
//! con ellos lo que pida el usuario. A cada aplicación se le cuenta qué fue de su aviso.

use std::sync::Arc;
use std::time::Duration;

use gpui::{AppContext as _, Context, SharedString, Task};

use super::{Mode, Shell, ShellEvent};
use crate::domain::notifications::{
    AFTER_HOVER, Center, Closure, DEFAULT_ACTION, Event, Notice, NotificationsPort, Reason, Row,
};
use crate::domain::panels::Panel;
use crate::domain::shared::service::ServiceError;

/// Por qué no llegan avisos, para decirlo en el centro.
pub(super) fn why(error: &ServiceError) -> SharedString {
    match error {
        ServiceError::Failed { detail, .. } => detail.clone().into(),
        other => other.to_string().into(),
    }
}

/// Lo que hay que contarle a la aplicación de un aviso.
enum Told {
    Invoked(u32, String),
    Closed(u32, Reason),
}

/// Lo que el escritorio lleva de los avisos, aparte de los avisos mismos.
pub(super) struct Board {
    /// Por qué no llegan avisos, si no llegan.
    note: Option<SharedString>,
    /// Las aplicaciones cuyo grupo de avisos está desplegado en el centro.
    unfolded: Vec<String>,
    /// Lo que le queda por asomar a cada aviso de los que se van solos.
    stays: Vec<(u32, Task<()>)>,
    /// Los que asoman con el puntero encima: mientras lo tengan no se van, tampoco si su
    /// aplicación manda una versión nueva.
    held: Vec<u32>,
    /// Lo que falta por contar a las aplicaciones de sus avisos, y quien se lo cuenta.
    told: async_channel::Sender<Told>,
    _teller: Task<()>,
}

impl Board {
    /// `note`: por qué no llegan avisos, si no llegan. Lo que pase con los que lleguen se le
    /// cuenta a su aplicación por `port`.
    pub fn new(
        note: Option<SharedString>,
        port: Arc<dyn NotificationsPort>,
        cx: &mut Context<Shell>,
    ) -> Self {
        let (told, teller) = teller(port, cx);
        Self {
            note,
            unfolded: Vec::new(),
            stays: Vec::new(),
            held: Vec::new(),
            told,
            _teller: teller,
        }
    }
}

/// Quien cuenta a las aplicaciones qué fue de sus avisos: uno solo, que lo dice en el orden en
/// que pasó y sin hacer esperar a la pantalla. Quien espera la respuesta a su aviso deja de
/// escuchar en cuanto se le dice que se cerró: la acción elegida tiene que llegarle antes.
fn teller(
    port: Arc<dyn NotificationsPort>,
    cx: &mut Context<Shell>,
) -> (async_channel::Sender<Told>, Task<()>) {
    let (sender, receiver) = async_channel::unbounded();
    let telling = cx.background_spawn(async move {
        while let Ok(told) = receiver.recv().await {
            let done = match told {
                Told::Invoked(id, action) => port.invoked(id, &action),
                Told::Closed(id, reason) => port.closed(id, reason),
            };
            if let Err(error) = done {
                eprintln!("linux-control-panel: {error}");
            }
        }
    });
    (sender, telling)
}

impl Shell {
    pub fn center(&self) -> &Center {
        &self.state.center
    }

    /// Por qué no llegan avisos, si no llegan: otro programa los atiende, o no hay bus.
    pub fn center_note(&self) -> Option<SharedString> {
        self.board.note.clone()
    }

    /// Los renglones del centro, con cada grupo plegado o desplegado como lo dejó el usuario.
    pub fn center_rows(&self) -> Vec<Row> {
        let unfolded = |app: &str| self.board.unfolded.iter().any(|open| open == app);
        self.state.center.rows(unfolded)
    }

    /// Despliega el grupo de avisos de `app`, o lo pliega.
    pub fn unfold_group(&mut self, app: &str, unfolded: bool, cx: &mut Context<Self>) {
        self.board.unfolded.retain(|open| open != app);
        if unfolded {
            self.board.unfolded.push(app.to_string());
        }
        cx.notify();
    }

    /// El usuario quita de en medio todos los avisos de `app`.
    pub fn clear_group(&mut self, app: &str, cx: &mut Context<Self>) {
        self.change_center(cx, |shell, _| shell.state.center.dismiss_app(app));
    }

    /// De qué aplicación es el aviso `id`, si sigue guardado.
    fn app_of(&self, id: u32) -> Option<String> {
        let notices = self.state.center.notices();
        let notice = notices.iter().find(|notice| notice.id == id)?;
        Some(notice.message.app.clone())
    }

    /// Despliega el grupo del aviso `id`: es lo que hace pulsar el que se ve de un grupo
    /// plegado.
    pub fn unfold_around(&mut self, id: u32, cx: &mut Context<Self>) {
        if let Some(app) = self.app_of(id) {
            self.unfold_group(&app, true, cx);
        }
    }

    /// Quita todos los avisos del grupo del aviso `id`.
    pub fn clear_around(&mut self, id: u32, cx: &mut Context<Self>) {
        if let Some(app) = self.app_of(id) {
            self.clear_group(&app, cx);
        }
    }

    /// Al cerrarse el centro, sus grupos vuelven a plegarse.
    pub(super) fn fold_groups(&mut self) {
        self.board.unfolded.clear();
    }

    /// Llegó algo al servicio de notificaciones.
    pub(super) fn receive(&mut self, events: Vec<Event>, cx: &mut Context<Self>) {
        if events.is_empty() {
            return;
        }
        // Con el centro abierto los avisos se ven llegar ahí, no bajo la barra. En la
        // demostración no hay barra bajo la que asomar, pero se enseñan igual.
        let watching = self.mode == Mode::Desktop && self.is_open(Panel::Notifications);
        let arrived = self.services.clock.now();
        self.change_center(cx, |shell, cx| {
            let mut closed = Vec::new();
            for event in events {
                match event {
                    Event::Posted { id, message } => {
                        let notice = Notice {
                            id,
                            arrived,
                            message,
                        };
                        let stay = notice.stay();
                        let posted = shell.state.center.post(notice, watching);
                        closed.extend(posted.closed);
                        // El que tiene el puntero encima sigue esperando a que lo suelte.
                        if posted.shown && !shell.board.held.contains(&id) {
                            shell.stay(id, stay, cx);
                        }
                    }
                    // Quien lo retira ya sabe que se cerró: no hay nada que contarle.
                    Event::Withdrawn(id) => {
                        shell.state.center.withdraw(id);
                    }
                }
            }
            closed
        });
    }

    /// Cambia el centro y deja todo acorde: paran las esperas de los avisos que ya no asoman, se
    /// avisa a quien los pinta y se cuenta a las aplicaciones lo que se cerró.
    fn change_center(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Self, &mut Context<Self>) -> Vec<Closure>,
    ) {
        let showing = |shell: &Self| -> Vec<u32> {
            let banners = shell.state.center.banners();
            banners.iter().map(|banner| banner.id).collect()
        };
        let before = showing(self);
        let closed = change(self, cx);
        let now = showing(self);
        self.board.stays.retain(|(id, _)| now.contains(id));
        self.board.held.retain(|id| now.contains(id));
        // Un grupo que se queda en un aviso, o en ninguno, ya no está desplegado.
        let center = &self.state.center;
        self.board.unfolded.retain(|app| center.count_of(app) > 1);
        if now != before {
            cx.emit(ShellEvent::PeeksChanged);
        }
        for (id, reason) in closed {
            self.tell(Told::Closed(id, reason));
        }
        cx.notify();
    }

    /// Deja asomar el aviso `id` ese tiempo y luego lo recoge. `None`: hasta que alguien lo
    /// quite.
    fn stay(&mut self, id: u32, stay: Option<Duration>, cx: &mut Context<Self>) {
        self.board.stays.retain(|(waiting, _)| *waiting != id);
        let Some(stay) = stay else {
            return;
        };
        let wait = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(stay).await;
            // Si el escritorio ya se cerró no queda nada que recoger.
            this.update(cx, |shell, cx| {
                shell.change_center(cx, |shell, _| {
                    shell.state.center.expire(id).into_iter().collect()
                });
            })
            .ok();
        });
        self.board.stays.push((id, wait));
    }

    /// El puntero se posa en un aviso que asoma, o lo suelta: mientras lo tiene encima no se va.
    pub fn hold_banner(&mut self, id: u32, over: bool, cx: &mut Context<Self>) {
        let Some(notice) = self.state.center.banners().iter().find(|b| b.id == id) else {
            return;
        };
        self.board.held.retain(|held| *held != id);
        if over {
            self.board.stays.retain(|(waiting, _)| *waiting != id);
            self.board.held.push(id);
        } else {
            let stay = notice.stay().map(|_| AFTER_HOVER);
            self.stay(id, stay, cx);
        }
    }

    /// Recoge todo lo que asoma: se abre el centro, o en pantalla hay otro espacio de trabajo.
    pub(super) fn retreat_banners(&mut self, cx: &mut Context<Self>) {
        if self.state.center.banners().is_empty() {
            return;
        }
        self.change_center(cx, |shell, _| shell.state.center.retreat());
    }

    /// El usuario quita un aviso de en medio.
    pub fn dismiss_notice(&mut self, id: u32, cx: &mut Context<Self>) {
        self.change_center(cx, |shell, _| {
            shell.state.center.dismiss(id).into_iter().collect()
        });
    }

    /// El usuario pulsa un aviso: se le dice a su aplicación, si lo esperaba, y se quita.
    pub fn open_notice(&mut self, id: u32, cx: &mut Context<Self>) {
        let Some(notice) = self.state.center.find(id) else {
            return;
        };
        if notice.has_default_action() {
            self.invoke_notice(id, DEFAULT_ACTION, cx);
        } else {
            self.dismiss_notice(id, cx);
        }
    }

    /// El usuario elige una acción de un aviso: se le dice a su aplicación y el aviso se quita.
    pub fn invoke_notice(&mut self, id: u32, action: &str, cx: &mut Context<Self>) {
        if self.state.center.find(id).is_none() {
            return;
        }
        // Antes la acción y después el cierre, en ese orden: así lo espera la aplicación.
        self.tell(Told::Invoked(id, action.to_string()));
        self.dismiss_notice(id, cx);
        // Lo que haya abierto la acción va delante: el centro ya cumplió.
        self.dismiss(Panel::Notifications, cx);
    }

    /// El usuario vacía el centro.
    pub fn clear_notices(&mut self, cx: &mut Context<Self>) {
        self.change_center(cx, |shell, _| shell.state.center.clear());
    }

    /// Pide que los avisos no asomen, o deja de pedirlo. Lo urgente asoma igual.
    pub fn set_quiet(&mut self, quiet: bool, cx: &mut Context<Self>) {
        if self.state.center.is_quiet() == quiet {
            return;
        }
        self.state.center.set_quiet(quiet);
        cx.notify();
    }

    /// Deja dicho qué fue de un aviso: [`teller`] se lo cuenta a su aplicación.
    fn tell(&self, told: Told) {
        // Solo falla con el escritorio ya cerrado: no queda nadie atendiendo a quien contárselo.
        let _ = self.board.told.try_send(told);
    }
}
