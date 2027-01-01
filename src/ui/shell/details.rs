//! El detalle de un control: se abre desde su pieza del panel o desde su icono de la barra, y en
//! él se elige una red, un dispositivo, por dónde suena o qué se captura.

use std::time::Duration;

use gpui::{AppContext as _, Context, SharedString};

use super::state::Signal;
use super::{Mode, Shell};
use crate::domain::audio::{self, Flow};
use crate::domain::detail::{Detail, Section};
use crate::domain::panels::{Hold, Panel, Source};
use crate::domain::radio::Radio;
use crate::domain::shared::service::ServiceError;
use crate::domain::{devices, networks};

/// Lo que tarda en verse el resultado de pedir que se busquen redes.
const SCAN: Duration = Duration::from_secs(3);
/// El diálogo de NetworkManager que pregunta la contraseña de una red.
const PASSWORD_DIALOG: &str = "nmtui-connect";

const NO_PASSWORD_DIALOG: &str = "Pide contraseña: conéctate con nmtui";

/// La lista que enseña cada detalle y lo que cambia en el panel al tocarla. El de captura no
/// lee nada: sus botones son siempre los mismos.
const fn list_of(detail: Detail) -> Option<Signal> {
    match detail {
        Detail::Wifi => Some(Signal::Networks),
        Detail::Bluetooth => Some(Signal::Devices),
        Detail::Sound => Some(Signal::Routes),
        Detail::Capture => None,
    }
}

const fn control_of(detail: Detail) -> Option<Signal> {
    match detail {
        Detail::Wifi => Some(Signal::Wifi),
        Detail::Bluetooth => Some(Signal::Bluetooth),
        Detail::Sound => Some(Signal::Sound),
        Detail::Capture => None,
    }
}

const fn failure(detail: Detail) -> &'static str {
    match detail {
        Detail::Wifi => "No se pudo conectar a la red",
        Detail::Bluetooth => "No se pudo conectar el dispositivo",
        Detail::Sound => "No se pudo cambiar de dispositivo",
        Detail::Capture => "No se pudo capturar la pantalla",
    }
}

impl Shell {
    /// El detalle que el panel de control enseña en vez de sus controles.
    pub fn detail(&self) -> Option<Detail> {
        self.detail
    }

    /// Si `detail` está a la vista.
    fn shows(&self, detail: Detail) -> bool {
        self.detail == Some(detail) && self.is_open(Panel::ControlCenter)
    }

    /// Abre el detalle de un control del panel, o vuelve a los controles.
    pub fn show_detail(&mut self, detail: Option<Detail>, cx: &mut Context<Self>) {
        if self.detail == detail {
            return;
        }
        self.detail = detail;
        self.detail_notice = None;
        // Al volver a los controles el detalle se va como estaba: se pliega para la próxima vez.
        if detail.is_some() {
            self.others = false;
        }
        if self.is_open(Panel::ControlCenter) {
            self.load_detail(cx);
        }
        cx.notify();
    }

    /// Se pulsa en la barra el icono de un control (`target`) o el del panel entero (`None`):
    /// abre el panel con eso a la vista, lo cambia si enseñaba otra cosa y lo cierra si ya lo
    /// enseñaba.
    pub fn press_control(&mut self, target: Option<Detail>, cx: &mut Context<Self>) {
        let open = self.is_open(Panel::ControlCenter);
        if self.mode == Mode::Demo {
            if !open || self.detail == target {
                self.toggle_panel(Panel::ControlCenter, cx);
            }
            self.show_detail(target, cx);
            return;
        }
        let pinned = open && self.hang.hold() == Some(Hold::Pinned);
        if pinned && self.detail != target {
            self.show_detail(target, cx);
            return;
        }
        if open {
            self.show_detail(target, cx);
        } else {
            self.detail = target;
        }
        self.press(Panel::ControlCenter, cx);
    }

    /// El puntero se posa en el icono de la barra de un control (`target`), o en el del panel
    /// entero (`None`), o sale de él.
    pub fn aim_control(
        &mut self,
        source: Source,
        target: Option<Detail>,
        over: bool,
        cx: &mut Context<Self>,
    ) {
        // En la demostración todo está ya a la vista.
        if self.mode == Mode::Demo {
            return;
        }
        if over {
            match (self.is_open(Panel::ControlCenter), self.hang.hold()) {
                // Fijo con un clic: rozar otro icono no le cambia lo que enseña.
                (true, Some(Hold::Pinned)) => {}
                // Abierto con el puntero: sigue al icono, como al recorrer los menús de una barra.
                (true, _) => self.show_detail(target, cx),
                // Cerrado: si se abre, será con esto.
                (false, _) => self.detail = target,
            }
        }
        self.aim(source, Panel::ControlCenter, over, cx);
    }

    /// Los renglones del detalle de `detail`.
    pub fn sections(&self, detail: Detail) -> Vec<Section> {
        let state = &self.state;
        let busy = self
            .busy
            .as_ref()
            .filter(|(of, _)| *of == detail)
            .map(|(_, id)| id.as_str());
        match detail {
            Detail::Wifi if state.wifi.is_on() => {
                networks::sections(&state.networks, busy, self.others)
            }
            Detail::Bluetooth if state.bluetooth.is_on() => devices::sections(&state.devices, busy),
            Detail::Sound => audio::sections(&state.routes),
            Detail::Capture => self.capture_sections(),
            // Apagada no hay nada que elegir.
            Detail::Wifi | Detail::Bluetooth => Vec::new(),
        }
    }

    /// Lo que se dice bajo los renglones de `detail`: que lo último que se pidió falló, o por
    /// qué no hay ninguno.
    pub fn detail_note(&self, detail: Detail) -> Option<SharedString> {
        if let Some(notice) = self
            .detail_notice
            .clone()
            .filter(|_| self.detail == Some(detail))
        {
            return Some(notice);
        }
        // El de captura siempre tiene botones: lo suyo es decir por qué falta alguno.
        if detail == Detail::Capture {
            return self.capture_note();
        }
        if !self.sections(detail).is_empty() {
            return None;
        }
        let listed = self.listed.contains(&detail);
        let state = &self.state;
        let note = match detail {
            Detail::Wifi => match state.wifi {
                Radio::Unavailable => "Este equipo no tiene Wi-Fi",
                Radio::Off => "El Wi-Fi está desactivado",
                Radio::On { .. } if self.scan.is_some() || !listed => "Buscando redes…",
                Radio::On { .. } => "No hay redes al alcance",
            },
            Detail::Bluetooth => match state.bluetooth {
                Radio::Unavailable => "Este equipo no tiene Bluetooth",
                Radio::Off => "El Bluetooth está desactivado",
                Radio::On { .. } if !listed => "Buscando dispositivos…",
                Radio::On { .. } => "No hay dispositivos emparejados",
            },
            Detail::Sound if !listed => "Buscando dispositivos…",
            Detail::Sound => "No hay dispositivos de audio",
            Detail::Capture => return None,
        };
        Some(note.into())
    }

    /// Despliega las redes que el sistema no conoce, o las vuelve a plegar.
    pub fn fold_others(&mut self, cx: &mut Context<Self>) {
        self.others = !self.others;
        cx.notify();
    }

    /// Se pulsa un renglón del detalle abierto.
    pub fn pick(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(detail) = self.detail else {
            return;
        };
        self.detail_notice = None;
        cx.notify();
        match detail {
            Detail::Wifi => self.join(id, cx),
            Detail::Bluetooth => self.link(id, cx),
            Detail::Sound => self.route(id, cx),
            Detail::Capture => self.pick_capture(id, cx),
        }
    }

    /// Entra en una red, o sale de la que está en uso.
    fn join(&mut self, ssid: &str, cx: &mut Context<Self>) {
        let Some(network) = self.state.networks.iter().find(|seen| seen.ssid == ssid) else {
            return;
        };
        let connected = network.connected;
        if !connected && !network.joins_directly() {
            self.ask_password(ssid, cx);
            return;
        }
        let (networks, name) = (self.services.networks.clone(), ssid.to_string());
        self.work(Detail::Wifi, ssid, !connected, cx, move || {
            if connected {
                networks.disconnect(&name)
            } else {
                networks.connect(&name)
            }
        });
    }

    /// Una red nueva con contraseña: la pregunta el diálogo de NetworkManager, en un terminal.
    fn ask_password(&mut self, ssid: &str, cx: &mut Context<Self>) {
        let mut command = vec![PASSWORD_DIALOG.to_string()];
        // El nombre lo pone quien emite la red: uno que se leería como una opción no se pasa, y
        // el diálogo deja elegirla.
        if !ssid.starts_with('-') {
            command.push(ssid.to_string());
        }
        match self.services.desktop.launch(&command, true) {
            // El diálogo necesita la pantalla; en la demostración todo sigue a la vista.
            Ok(()) if self.mode == Mode::Desktop => self.close_panels(cx),
            Ok(()) => {}
            Err(error) => {
                eprintln!("linux-control-panel: {error}");
                self.detail_notice = Some(NO_PASSWORD_DIALOG.into());
            }
        }
    }

    /// Conecta un dispositivo emparejado, o desconecta el que lo está.
    fn link(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(device) = self.state.devices.iter().find(|known| known.id == id) else {
            return;
        };
        let connected = device.connected;
        let (devices, device) = (self.services.devices.clone(), id.to_string());
        self.work(Detail::Bluetooth, id, !connected, cx, move || {
            if connected {
                devices.disconnect(&device)
            } else {
                devices.connect(&device)
            }
        });
    }

    /// Elige por dónde sale o entra el sonido. Se enseña ya elegido: el sistema lo hace al
    /// momento.
    fn route(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some((flow, name)) = Flow::of_row(id) else {
            return;
        };
        self.state.routes = self.state.routes.clone().selecting(flow, name);
        let (routes, name) = (self.services.routes.clone(), name.to_string());
        self.work(Detail::Sound, id, false, cx, move || {
            routes.select(flow, &name)
        });
    }

    /// Pide algo al sistema para el renglón `id` sin esperar por ello. Con `waits`, el renglón
    /// dice que está en ello hasta que conteste. Al acabar se lee cómo quedó todo.
    fn work(
        &mut self,
        detail: Detail,
        id: &str,
        waits: bool,
        cx: &mut Context<Self>,
        job: impl FnOnce() -> Result<(), ServiceError> + Send + 'static,
    ) {
        let mark = (detail, id.to_string());
        if waits {
            self.busy = Some(mark.clone());
        }
        self.asked += 1;
        let request = self.asked;
        cx.spawn(async move |this, cx| {
            let done = cx.background_spawn(async move { job() }).await;
            // Si el escritorio ya se cerró no queda nada que poner al día.
            this.update(cx, |shell, cx| {
                if shell.busy.as_ref() == Some(&mark) {
                    shell.busy = None;
                }
                if let Err(error) = done {
                    eprintln!("linux-control-panel: {error}");
                    // Bajo la lista se dice que falló lo último que se pidió en ella: no lo de
                    // antes, que ya se sustituyó, ni lo de un detalle que ya no está a la vista.
                    if shell.asked == request && shell.detail == Some(detail) {
                        shell.detail_notice = Some(failure(detail).into());
                    }
                }
                for signal in list_of(detail).into_iter().chain(control_of(detail)) {
                    shell.reread(signal, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Lee lo que enseña el detalle abierto. Para el Wi-Fi pide además que se busquen redes: eso
    /// tarda, así que se vuelve a leer al rato.
    pub(super) fn load_detail(&mut self, cx: &mut Context<Self>) {
        self.scan = None;
        let Some(detail) = self.detail else {
            return;
        };
        if let Some(list) = list_of(detail) {
            self.reread(list, cx);
        }
        if detail != Detail::Wifi || !self.state.wifi.is_on() {
            return;
        }
        let networks = self.services.networks.clone();
        self.scan = Some(cx.spawn(async move |this, cx| {
            // Si no deja buscar (acaba de hacerlo, o la radio se apagó) se enseña lo que ya ve.
            let _ = cx.background_spawn(async move { networks.rescan() }).await;
            cx.background_executor().timer(SCAN).await;
            // Si el escritorio ya se cerró no queda nada que poner al día.
            this.update(cx, |shell, cx| {
                // Soltar la tarea desde dentro de ella la cancelaría antes de acabar.
                if let Some(scan) = shell.scan.take() {
                    scan.detach();
                }
                if shell.shows(Detail::Wifi) {
                    shell.reread(Signal::Networks, cx);
                }
                cx.notify();
            })
            .ok();
        }));
    }

    /// Un servicio avisa de que algo cambió: se vuelve a leer, y con ello la lista que enseñe de
    /// él el detalle abierto.
    pub(super) fn hear(&mut self, signal: Signal, cx: &mut Context<Self>) {
        // Con la vista de los espacios abierta, sus ventanas se retratan otra vez.
        if signal == Signal::Workspaces && self.is_open(Panel::Workspaces) {
            self.refresh_previews(cx);
            return;
        }
        self.reread(signal, cx);
        let Some(detail) = Detail::ALL
            .into_iter()
            .find(|detail| control_of(*detail) == Some(signal))
        else {
            return;
        };
        if !self.shows(detail) {
            return;
        }
        if detail == Detail::Wifi && self.scan.is_none() {
            // Al encenderse o al cambiar de red, lo que hay en el aire se mira otra vez. Con una
            // búsqueda ya pedida basta con leer: conectar avisa varias veces seguidas.
            self.load_detail(cx);
        } else if let Some(list) = list_of(detail) {
            self.reread(list, cx);
        }
    }

    /// Anota que la lista de `signal` ya se leyó. Dice si era la primera vez.
    pub(super) fn mark_listed(&mut self, signal: Signal) -> bool {
        let Some(detail) = Detail::ALL
            .into_iter()
            .find(|detail| list_of(*detail) == Some(signal))
        else {
            return false;
        };
        if self.listed.contains(&detail) {
            return false;
        }
        self.listed.push(detail);
        true
    }
}
