//! El escritorio: lo que se sabe del sistema, qué panel está abierto y lo que el usuario puede
//! hacer. La barra y los paneles lo observan y le piden los cambios.

use std::sync::Arc;
use std::time::Duration;

use gpui::{AppContext as _, Context, EventEmitter, SharedString, Task};

use crate::domain::detail::Detail;
use crate::domain::launcher::Hit;
use crate::domain::layout::Control;
use crate::domain::memory::demo;
use crate::domain::panels::Hang;
use crate::domain::power::PowerAction;
use crate::domain::shared::service::{Changed, ServiceError, Watch};
use crate::domain::sound::Level;

mod capture;
mod clock;
mod controls;
mod details;
mod hud;
mod notices;
mod panels;
mod previews;
mod spotlight;
pub mod state;
#[cfg(test)]
mod tests;
mod vitals;
mod voice;
mod workspaces;

use state::{News, Signal};
pub use state::{Services, State};

/// Lo que se espera tras un aviso antes de leer: los avisos llegan a ráfagas.
const SETTLE: Duration = Duration::from_millis(60);

pub use crate::domain::panels::{Hold, Panel};
pub use panels::MotionProbe;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// El escritorio de verdad: un panel a la vez, que se cierra al usarlo o al salir de él.
    Desktop,
    /// La ventana de demostración: todas las piezas a la vista.
    Demo,
}

pub enum ShellEvent {
    /// Se abrió, se cerró o se cambió de panel.
    PanelsChanged,
    /// El puntero se posó en un elemento de la barra que abre un panel: puede que se abra
    /// enseguida, y quien lo pinta puede ir preparándose.
    Aimed,
    /// En pantalla hay otro espacio de trabajo: lo que se sabía de ella ya no vale.
    SpaceChanged,
    /// Cambió lo que asoma sin abrir nada: los avisos o el volumen.
    PeeksChanged,
}

pub struct Shell {
    services: Services,
    mode: Mode,
    state: State,
    clock: SharedString,
    open: Vec<Panel>,
    /// En el escritorio: qué cuelga de la barra y dónde anda el puntero.
    hang: Hang,
    /// La espera en marcha para abrir o cerrar lo que cuelga.
    waiting: Option<Task<()>>,
    /// La orden de apagar o reiniciar que espera su segunda pulsación, y lo que le queda.
    armed: Option<PowerAction>,
    disarm: Option<Task<()>>,
    query: String,
    hits: Vec<Hit>,
    selected: usize,
    /// Aviso para el menú del sistema; por ejemplo, que la elección no se pudo guardar.
    notice: Option<SharedString>,
    /// El control cuyo último cambio falló.
    trouble: Option<Control>,
    /// El volumen que falta por escribir y si además hay que quitar el silencio.
    volume_wanted: Option<(Level, bool)>,
    volume_writer: Option<Task<()>>,
    /// El detalle que el panel de control enseña en vez de sus controles.
    detail: Option<Detail>,
    /// Los detalles cuya lista ya se leyó alguna vez: hasta entonces no se sabe si está vacía.
    listed: Vec<Detail>,
    /// El renglón al que se le pidió conectarse y aún no ha contestado.
    busy: Option<(Detail, String)>,
    /// Lo que se dice en el detalle cuando lo último que se pidió falló, y cuántas cosas se han
    /// pedido: el fallo de una anterior ya no se cuenta.
    detail_notice: Option<SharedString>,
    asked: u64,
    /// En el detalle del Wi-Fi, las redes que el sistema no conoce están desplegadas.
    others: bool,
    /// La búsqueda de redes en marcha: tarda unos segundos en dar resultado.
    scan: Option<Task<()>>,
    /// Mientras se graba la pantalla: quien pone al día lo que lleva la grabación.
    timer: Option<Task<()>>,
    /// Lo que se lleva de los avisos: cuáles asoman y hasta cuándo, y qué contar de ellos.
    board: notices::Board,
    /// El volumen que asoma cuando cambia desde fuera.
    hud: hud::Hud,
    /// Las imágenes de las ventanas, para la vista de los espacios.
    pictures: previews::Pictures,
    /// Cómo fue el último movimiento de lo que cuelga de la barra: lo apunta quien lo pinta.
    motion: MotionProbe,
    /// El monitor del equipo: quien mira sus constantes y dónde quedaron sus cifras en la barra.
    monitor: vitals::Monitor,
    /// Lo que se lleva de Hex: quien le pregunta cómo está y lo que tiene pedido.
    dictaphone: voice::Dictaphone,
    _signals: Task<()>,
    _clock: Task<()>,
    _watches: Vec<Watch>,
}

impl EventEmitter<ShellEvent> for Shell {}

impl Shell {
    pub fn new(services: Services, state: State, mode: Mode, cx: &mut Context<Self>) -> Self {
        let (sender, receiver) = async_channel::unbounded();
        let changed = |signal: Signal| -> Changed {
            let sender = sender.clone();
            Arc::new(move || {
                // Si falla es que el escritorio ya se cerró: no queda a quién avisar.
                let _ = sender.try_send(signal);
            })
        };
        let watches = [
            services.sound.watch(changed(Signal::Sound)),
            services.wifi.watch(changed(Signal::Wifi)),
            services.bluetooth.watch(changed(Signal::Bluetooth)),
            services.media.watch(changed(Signal::Media)),
            services.color_scheme.watch(changed(Signal::ColorScheme)),
            services.desktop.watch(changed(Signal::ActiveWindow)),
            services.workspaces.watch(changed(Signal::Workspaces)),
        ];
        let mut watches: Vec<Watch> = watches
            .into_iter()
            .filter_map(|watch| {
                watch
                    .map_err(|error| eprintln!("linux-control-panel: sin avisos en vivo: {error}"))
                    .ok()
            })
            .collect();
        // Si otro programa atiende ya las notificaciones, el centro lo dice en vez de callar.
        let center_note = match services.notifications.watch(changed(Signal::Notifications)) {
            Ok(watch) => {
                watches.push(watch);
                None
            }
            Err(error) => {
                eprintln!("linux-control-panel: sin notificaciones: {error}");
                Some(notices::why(&error))
            }
        };
        let signals = cx.spawn(async move |this, cx| {
            while let Ok(first) = receiver.recv().await {
                // El volumen se lee ya, para que quien pulsa su tecla lo vea al momento, y otra
                // vez con lo demás, cuando la ráfaga acabe.
                let now = first == Signal::Sound;
                if now && this.update(cx, |shell, cx| shell.hear(first, cx)).is_err() {
                    return;
                }
                cx.background_executor().timer(SETTLE).await;
                let mut pending = vec![first];
                while let Ok(next) = receiver.try_recv() {
                    if !pending.contains(&next) {
                        pending.push(next);
                    }
                }
                for signal in pending {
                    if this.update(cx, |shell, cx| shell.hear(signal, cx)).is_err() {
                        return;
                    }
                }
            }
        });
        let clock = cx.spawn(async move |this, cx| {
            while let Ok(wait) = this.update(cx, |shell, cx| shell.tick(cx)) {
                cx.background_executor().timer(wait).await;
            }
        });
        let board = notices::Board::new(center_note, services.notifications.clone(), cx);
        let mut shell = Self {
            clock: state.moment.label().into(),
            services,
            mode,
            state,
            open: Vec::new(),
            hang: Hang::default(),
            waiting: None,
            armed: None,
            disarm: None,
            query: String::new(),
            hits: Vec::new(),
            selected: 0,
            notice: None,
            trouble: None,
            volume_wanted: None,
            volume_writer: None,
            detail: None,
            listed: Vec::new(),
            busy: None,
            detail_notice: None,
            asked: 0,
            others: false,
            scan: None,
            timer: None,
            board,
            hud: hud::Hud::new(cx),
            pictures: previews::Pictures::default(),
            motion: MotionProbe::default(),
            monitor: vitals::Monitor::default(),
            dictaphone: voice::Dictaphone::default(),
            _signals: signals,
            _clock: clock,
            _watches: watches,
        };
        if mode == Mode::Demo {
            shell.open = vec![
                Panel::ControlCenter,
                Panel::Spotlight,
                Panel::SystemMenu,
                Panel::Workspaces,
            ];
            shell.query = demo::QUERY.to_string();
            shell.search();
            shell.preview_now();
        }
        shell.watch_vitals(cx);
        shell.watch_voice(cx);
        shell
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn services(&self) -> &Services {
        &self.services
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn clock(&self) -> SharedString {
        self.clock.clone()
    }

    pub fn notice(&self) -> Option<SharedString> {
        self.notice.clone()
    }

    /// Si el último cambio pedido a `control` falló.
    pub fn is_troubled(&self, control: Control) -> bool {
        self.trouble == Some(control)
    }

    /// Si la elección de tema dura más que esta sesión.
    pub fn keeps_settings(&self) -> bool {
        self.services.settings.persists()
    }

    pub fn open_panels(&self) -> &[Panel] {
        &self.open
    }

    pub fn is_open(&self, panel: Panel) -> bool {
        self.open.contains(&panel)
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn hits(&self) -> &[Hit] {
        &self.hits
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn quit(&mut self, cx: &mut Context<Self>) {
        cx.quit();
    }

    /// Vuelve a mirar qué fondo de pantalla hay.
    pub fn refresh_wallpaper(&mut self, cx: &mut Context<Self>) {
        self.reread(Signal::Wallpaper, cx);
    }

    /// Pide un cambio al sistema sin esperar por él: lo pedido ya se enseña, y al acabar se lee
    /// cómo quedó de verdad.
    fn ask(
        &mut self,
        control: Control,
        signal: Signal,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Services) -> Result<(), ServiceError> + Send + 'static,
    ) {
        self.trouble = None;
        cx.notify();
        let services = self.services.clone();
        cx.spawn(async move |this, cx| {
            let (done, news) = cx
                .background_spawn(async move {
                    let done = work(&services);
                    (done, state::read(&services, signal))
                })
                .await;
            // Si el escritorio ya se cerró no queda nada que poner al día.
            this.update(cx, |shell, cx| {
                if let Err(error) = done {
                    shell.fail(control, &error, cx);
                }
                shell.learn(signal, news, cx);
            })
            .ok();
        })
        .detach();
    }

    fn fail(&mut self, control: Control, error: &ServiceError, cx: &mut Context<Self>) {
        eprintln!("linux-control-panel: {error}");
        self.trouble = Some(control);
        cx.notify();
    }

    /// Lee del sistema, sin bloquear, lo que `signal` dice que pudo cambiar.
    fn reread(&mut self, signal: Signal, cx: &mut Context<Self>) {
        let services = self.services.clone();
        cx.spawn(async move |this, cx| {
            let news = cx
                .background_spawn(async move { state::read(&services, signal) })
                .await;
            // Si el escritorio ya se cerró no queda nada que poner al día.
            this.update(cx, |shell, cx| shell.learn(signal, news, cx))
                .ok();
        })
        .detach();
    }

    fn learn(&mut self, signal: Signal, news: Result<News, ServiceError>, cx: &mut Context<Self>) {
        // Tras una lectura fallida, la siguiente no trae un cambio: trae la primera noticia.
        let blind = self.state.heard(signal, news.is_ok());
        let news = match news {
            Ok(News::Notices(events)) => return self.receive(events, cx),
            Ok(news) => news,
            Err(error) => {
                eprintln!("linux-control-panel: {error}");
                let Some(news) = state::silence(signal) else {
                    return;
                };
                news
            }
        };
        // Mientras se arrastra el volumen manda la mano del usuario, no el eco del sistema.
        if signal == Signal::Sound && (self.volume_wanted.is_some() || self.volume_writer.is_some())
        {
            return;
        }
        let (space, sound) = (self.state.workspaces.active(), self.state.sound);
        // La primera lectura de una lista cuenta aunque venga vacía: ya se sabe que lo está.
        let first = self.mark_listed(signal);
        if !self.state.apply(news) && !first {
            return;
        }
        match signal {
            Signal::Apps => self.search(),
            // Cambió sin que nadie moviera su deslizador: asoma un momento.
            Signal::Sound if !blind => self.sound_moved(sound, cx),
            // Con el modo puede cambiar también el fondo de pantalla.
            Signal::ColorScheme => self.reread(Signal::Wallpaper, cx),
            Signal::Workspaces => {
                self.pictures.overtake();
                // De una ventana que se cerró no se guarda la imagen.
                self.pictures.album.retain(&self.state.workspaces);
                if self.state.workspaces.active() != space {
                    self.space_changed(cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }
}
