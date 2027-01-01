//! Capturar la pantalla y grabarla: lo que hacen los botones del detalle de captura, sus
//! ajustes y el indicador de la barra.

use std::time::Duration;

use gpui::{AppContext as _, Context, SharedString};

use super::{Mode, Shell};
use crate::domain::capture::{self, Choice, Recorder, Setting, Tweak};
use crate::domain::detail::Section;
use crate::domain::layout::{Control, Rect};
use crate::domain::recording;
use crate::domain::screen::Area;
use crate::domain::settings::Settings;
use crate::domain::shared::service::ServiceError;

/// Lo que tarda un panel en quitarse de la pantalla, con margen: lo que capture la pantalla
/// entera espera a que ya no salga en ella.
pub const CLEARS_IN: Duration = Duration::from_millis(400);

const NO_RECORDER: &str = "Para grabar hace falta gpu-screen-recorder";
const NOT_SAVED: &str = "Los ajustes no se pudieron guardar";

impl Shell {
    /// Cómo está la grabación de la pantalla.
    pub fn recorder(&self) -> Recorder {
        let recorder = &self.services.recorder;
        if recorder.is_recording() {
            Recorder::Recording
        } else if recorder.is_available() {
            Recorder::Idle
        } else {
            Recorder::Missing
        }
    }

    pub fn is_recording(&self) -> bool {
        self.services.recorder.is_recording()
    }

    /// Cuánto lleva la grabación en marcha, como lo dice la barra. `None`: no se graba.
    pub fn recording_time(&self) -> Option<SharedString> {
        let elapsed = self.services.recorder.elapsed()?;
        Some(recording::timer(elapsed).into())
    }

    /// Los ajustes de la grabación, si hay con qué grabar.
    pub fn capture_settings(&self) -> Vec<Setting> {
        if self.recorder() == Recorder::Missing {
            return Vec::new();
        }
        capture::settings(self.state.settings.recording)
    }

    /// Cambia un ajuste de la grabación y lo guarda. Mientras se graba no se tocan: lo que se
    /// está grabando ya empezó con los suyos.
    pub fn tweak_recording(&mut self, tweak: Tweak, cx: &mut Context<Self>) {
        if self.is_recording() {
            return;
        }
        let recording = tweak.applied(self.state.settings.recording);
        self.choose(
            Settings {
                recording,
                ..self.state.settings
            },
            cx,
        );
        // El aviso del menú del sistema aquí no se ve: se dice también en el detalle.
        self.detail_notice = self.notice.is_some().then(|| NOT_SAVED.into());
    }

    /// Dónde está cada ventana del espacio en pantalla: entre ellas se elige la que se captura.
    fn windows(&self) -> Vec<Rect> {
        let spaces = &self.state.workspaces;
        spaces
            .list()
            .iter()
            .filter(|space| spaces.is_active(space.id))
            .flat_map(|space| space.windows.iter().map(|window| window.rect))
            .collect()
    }

    /// Los botones del detalle de captura.
    pub(super) fn capture_sections(&self) -> Vec<Section> {
        capture::sections(!self.windows().is_empty(), self.recorder())
    }

    /// Lo que se dice bajo ellos: por qué no se puede grabar, si no se puede.
    pub(super) fn capture_note(&self) -> Option<SharedString> {
        (self.recorder() == Recorder::Missing).then(|| NO_RECORDER.into())
    }

    /// Se pulsa un botón del detalle de captura.
    pub(super) fn pick_capture(&mut self, id: &str, cx: &mut Context<Self>) {
        match Choice::of(id) {
            Some(Choice::Shoot(area)) => self.shoot(area, cx),
            Some(Choice::Record { region }) => self.record(region, cx),
            Some(Choice::Stop) => self.stop_recording(cx),
            None => {}
        }
    }

    /// Guarda como imagen lo que hay en `area`.
    pub fn shoot(&mut self, area: Area, cx: &mut Context<Self>) {
        let wait = self.clear_screen(area == Area::Screen, cx);
        let (screen, windows) = (self.services.screen.clone(), self.windows());
        self.capturing(wait, cx, move || screen.capture(area, &windows).map(|_| ()));
    }

    /// Empieza a grabar la pantalla entera o, con `region`, la zona que el usuario marque.
    pub fn record(&mut self, region: bool, cx: &mut Context<Self>) {
        let wait = self.clear_screen(!region, cx);
        let (recorder, how) = (
            self.services.recorder.clone(),
            self.state.settings.recording,
        );
        self.capturing(wait, cx, move || recorder.start(region, how).map(|_| ()));
    }

    /// Mientras se graba, la barra dice cuánto lleva: se repinta cada segundo. Así se entera
    /// también de que una grabación se paró sola.
    fn follow_recording(&mut self, cx: &mut Context<Self>) {
        if self.timer.is_some() || !self.is_recording() {
            return;
        }
        self.timer = Some(cx.spawn(async move |this, cx| {
            loop {
                let wait = this.update(cx, |shell, cx| {
                    cx.notify();
                    let elapsed = shell.services.recorder.elapsed()?;
                    Some(recording::until_next_second(elapsed))
                });
                let Ok(Some(wait)) = wait else {
                    break;
                };
                cx.background_executor().timer(wait).await;
            }
            // Si el escritorio ya se cerró no queda nada que soltar.
            this.update(cx, |shell, _| {
                // Soltar la tarea desde dentro de ella la cancelaría antes de acabar.
                if let Some(timer) = shell.timer.take() {
                    timer.detach();
                }
            })
            .ok();
        }));
    }

    /// Deja de grabar: el vídeo queda guardado.
    pub fn stop_recording(&mut self, cx: &mut Context<Self>) {
        let recorder = self.services.recorder.clone();
        self.capturing(Duration::ZERO, cx, move || recorder.stop().map(|_| ()));
    }

    /// Quita los paneles para que no salgan en lo que se va a capturar, y dice cuánto hay que
    /// esperar a que se hayan ido. Solo se espera si se captura la pantalla entera (`whole`):
    /// para una zona o una ventana, el usuario tarda más en elegirla que ellos en irse.
    fn clear_screen(&mut self, whole: bool, cx: &mut Context<Self>) -> Duration {
        // En la demostración todo sigue a la vista.
        if self.mode != Mode::Desktop {
            return Duration::ZERO;
        }
        let shown = !self.open.is_empty();
        self.close_panels(cx);
        if whole && shown {
            CLEARS_IN
        } else {
            Duration::ZERO
        }
    }

    /// Hace `job` pasado `wait`, sin esperar por él. Si falla, lo dice el control de captura.
    fn capturing(
        &mut self,
        wait: Duration,
        cx: &mut Context<Self>,
        job: impl FnOnce() -> Result<(), ServiceError> + Send + 'static,
    ) {
        if self.trouble == Some(Control::Capture) {
            self.trouble = None;
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            if !wait.is_zero() {
                cx.background_executor().timer(wait).await;
            }
            let done = cx.background_spawn(async move { job() }).await;
            // Si el escritorio ya se cerró no queda dónde avisar.
            this.update(cx, |shell, cx| {
                if let Err(error) = done {
                    shell.fail(Control::Capture, &error, cx);
                }
                shell.follow_recording(cx);
                // La barra y el detalle dicen si se está grabando.
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
