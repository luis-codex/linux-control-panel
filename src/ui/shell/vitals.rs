//! El monitor del equipo: mientras la barra lo lleve, cada poco se mira cuánto trabajan el
//! procesador y la gráfica y cuánta memoria y disco quedan, y se guarda lo que van diciendo para
//! pintar sus gráficas.

use gpui::{AppContext as _, Context, Task};

use super::{Panel, Shell};
use crate::domain::settings::Settings;
use crate::domain::vitals::{EVERY, History, Vitals, readouts};

#[derive(Default)]
pub(super) struct Monitor {
    /// La x del centro de las cifras del monitor en la barra: de ahí cuelga su pieza. La dice
    /// la barra al pintarlas.
    spot: Option<f32>,
    /// Quien mira las constantes cada poco.
    sampler: Option<Task<()>>,
    /// Lo que han ido diciendo en los dos últimos minutos: una lectura cada vez que se miran.
    history: History,
}

impl Shell {
    /// Lo último que se supo del equipo.
    pub fn vitals(&self) -> &Vitals {
        &self.state.vitals
    }

    /// Lo que el equipo ha ido diciendo en los dos últimos minutos, para sus gráficas.
    pub fn history(&self) -> &History {
        &self.monitor.history
    }

    /// Si la barra lleva el monitor.
    pub fn shows_monitor(&self) -> bool {
        self.state.settings.system_monitor
    }

    /// Dónde quedaron las cifras del monitor en la barra, si ya se pintaron.
    pub fn monitor_spot(&self) -> Option<f32> {
        self.monitor.spot
    }

    /// La barra pintó las cifras del monitor con el centro en `spot`: su pieza cuelga de ahí.
    pub fn place_monitor(&mut self, spot: f32, cx: &mut Context<Self>) {
        self.monitor.spot = Some(spot);
        cx.notify();
    }

    /// Pone o quita el monitor de la barra, y lo guarda.
    pub fn set_system_monitor(&mut self, on: bool, cx: &mut Context<Self>) {
        // Sin sus cifras en la barra, su pieza no tiene de dónde colgar.
        if !on && self.is_open(Panel::Monitor) {
            self.toggle_panel(Panel::Monitor, cx);
        }
        self.choose(
            Settings {
                system_monitor: on,
                ..self.state.settings
            },
            cx,
        );
        self.watch_vitals(cx);
    }

    /// Pone en marcha a quien mira las constantes del equipo, o lo para, según lleve la barra
    /// el monitor o no.
    pub(super) fn watch_vitals(&mut self, cx: &mut Context<Self>) {
        if !self.shows_monitor() {
            if self.monitor.sampler.take().is_some() {
                self.services.vitals.rest();
            }
            self.monitor.spot = None;
            // Lo de antes de quitarlo no cuenta al volver a ponerlo: entre medias no se miró.
            self.monitor.history = History::default();
            if self.state.vitals != Vitals::default() {
                self.state.vitals = Vitals::default();
                cx.notify();
            }
            return;
        }
        if self.monitor.sampler.is_some() {
            return;
        }
        let port = self.services.vitals.clone();
        self.monitor.history = port.past();
        self.monitor.sampler = Some(cx.spawn(async move |this, cx| {
            loop {
                let port = port.clone();
                let vitals = cx.background_spawn(async move { port.read() }).await;
                // Si el escritorio ya se cerró no queda a quién contárselo.
                let told = this.update(cx, |shell, cx| shell.learn_vitals(vitals, cx));
                if told.is_err() {
                    return;
                }
                cx.background_executor().timer(EVERY).await;
            }
        }));
    }

    /// Anota lo que se acaba de mirar. Solo se repinta si cambia algo de lo que se ve: las cifras
    /// de la barra, o cualquier cosa con su pieza abierta, que también enseña lo que van diciendo.
    fn learn_vitals(&mut self, vitals: Vitals, cx: &mut Context<Self>) {
        let before = self.monitor.history.clone();
        // Cada lectura cuenta, aunque diga lo mismo que la anterior: es otro momento.
        self.monitor.history.note(&vitals);
        let drawn = self.is_open(Panel::Monitor)
            && (self.monitor.history != before || self.state.vitals != vitals);
        let told = readouts(&self.state.vitals) != readouts(&vitals);
        self.state.vitals = vitals;
        if drawn || told {
            cx.notify();
        }
    }
}
