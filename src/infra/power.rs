//! Apagar y reiniciar por systemd: `systemctl` se lo pide a logind, que se lo permite sin
//! contraseña a quien está sentado delante del equipo.

use crate::domain::power::{PowerAction, PowerPort};
use crate::domain::shared::service::ServiceError;
use crate::infra::shared::process;

#[cfg(test)]
mod tests;

pub struct SystemdPower;

impl PowerPort for SystemdPower {
    fn run(&self, action: PowerAction) -> Result<(), ServiceError> {
        let (program, args) = command(action);
        // Si logind pide la contraseña, `systemctl` espera a que se escriba: sin plazo.
        process::patient(program, args).map(drop)
    }
}

/// La orden que hace `action`.
fn command(action: PowerAction) -> (&'static str, &'static [&'static str]) {
    match action {
        PowerAction::Restart => ("systemctl", &["reboot"]),
        PowerAction::ShutDown => ("systemctl", &["poweroff"]),
    }
}
