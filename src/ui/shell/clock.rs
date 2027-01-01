//! La hora de la barra.

use std::time::Duration;

use gpui::Context;

use super::Shell;

/// Cada cuánto, como mucho, se vuelve a mirar la hora: tras suspender el equipo el reloj no puede
/// quedarse atrás un minuto entero.
const CLOCK_CHECK: u8 = 15;

impl Shell {
    /// Pone la hora al día y dice cuánto esperar para volver a mirarla.
    pub(super) fn tick(&mut self, cx: &mut Context<Self>) -> Duration {
        let moment = self.services.clock.now();
        let label = moment.label();
        self.state.moment = moment;
        if label != self.clock.as_ref() {
            self.clock = label.into();
            cx.notify();
        }
        Duration::from_secs(u64::from(moment.until_next_minute().min(CLOCK_CHECK)))
    }
}
