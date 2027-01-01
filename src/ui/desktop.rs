//! Las superficies del escritorio: la barra, siempre arriba; la de lo que cuelga de ella,
//! siempre puesta y vacía hasta que se abre algo; y la del buscador, solo mientras está abierto.
//! Son capas de Wayland (layer-shell), no ventanas: la barra reserva su franja y las ventanas se
//! colocan debajo.
//!
//! Si la pantalla se va (se desenchufa el monitor), el compositor cierra las capas. El escritorio
//! sigue en marcha sin ellas, atendiendo a lo demás, y las vuelve a poner cuando hay dónde.

use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyWindowHandle, App, AppContext as _, Context, DisplayEvent, DisplayId, Entity, QuitMode,
    Subscription, Task, WindowHandle, WindowId,
};
use image::RgbImage;

use crate::domain::layout::BAR_HEIGHT;
use crate::domain::screen;
use crate::domain::shared::service::ServiceError;
use crate::ui::menu_bar::BarView;
use crate::ui::shell::{Panel, Shell, ShellEvent};

mod hanging;
mod layers;
mod reach;
mod search;
#[cfg(test)]
mod tests;

pub use hanging::{HangingView, Pace};
pub use layers::NAMESPACE;
pub use search::SearchView;

/// Lo que se guarda la captura de la pantalla después de cerrar: quien reabre enseguida usa la
/// misma, porque una nueva saldría con el panel que aún se está yendo.
const LINGER: Duration = Duration::from_millis(600);
/// Lo que se espera para volver a poner las capas que el compositor cerró, por si sigue habiendo
/// pantalla. Cada intento seguido espera el doble, hasta doblar [`RETURN_DOUBLINGS`] veces: medio
/// minuto. Cuando las pantallas cambian se intenta al momento.
const RETURN: Duration = Duration::from_millis(500);
const RETURN_DOUBLINGS: u32 = 6;
/// Dónde cae en la pantalla la esquina de las superficies de los paneles: justo bajo la barra.
const ORIGIN: (f32, f32) = (0.0, BAR_HEIGHT);

#[derive(Debug, thiserror::Error)]
pub enum DesktopError {
    #[error("el compositor no anuncia ninguna pantalla")]
    NoDisplay,
    #[error("no se pudo abrir la barra: {0}")]
    Bar(String),
    #[error("no se pudo abrir la superficie de los paneles: {0}")]
    Panels(String),
}

/// Las capas que están siempre puestas, y en qué pantalla.
struct Surfaces {
    display: DisplayId,
    /// Tamaño de la pantalla, en px lógicos.
    stage: (f32, f32),
    bar: AnyWindowHandle,
    hanging: WindowHandle<HangingView>,
}

pub struct Desktop {
    shell: Entity<Shell>,
    /// `None`: no hay pantalla donde ponerlas, o el compositor las acaba de cerrar.
    surfaces: Option<Surfaces>,
    /// Capas de antes que quizá sigan abiertas: se quitan al poner las nuevas.
    leftover: Vec<AnyWindowHandle>,
    search: Option<WindowHandle<SearchView>>,
    /// Lo que había en pantalla la última vez que se miró, mientras sirva: es lo que se ve a
    /// través del cristal.
    backdrop: Option<Arc<RgbImage>>,
    capturing: Option<Task<()>>,
    forgetting: Option<Task<()>>,
    /// La vuelta de las capas, pendiente, y cuántas veces seguidas se ha intentado.
    returning: Option<Task<()>>,
    tries: u32,
    _subscriptions: [Subscription; 3],
}

impl Desktop {
    /// Abre la barra en la pantalla principal y deja lista la superficie de los paneles.
    pub fn start(shell: Entity<Shell>, cx: &mut App) -> Result<Entity<Self>, DesktopError> {
        // Sin pantalla no hay capas, y sin ventanas GPUI daría la aplicación por acabada: esta
        // solo acaba cuando se le pide.
        cx.set_quit_mode(QuitMode::Explicit);
        let desktop = cx.new(|cx| {
            let events = cx.subscribe(&shell, |desktop: &mut Self, _, event, cx| match event {
                ShellEvent::Aimed => desktop.capture(cx),
                ShellEvent::PanelsChanged | ShellEvent::PeeksChanged => desktop.sync(cx),
                ShellEvent::SpaceChanged => desktop.moved(),
            });
            let weak = cx.weak_entity();
            let closed = cx.on_window_closed(move |cx, window| {
                // Si el escritorio ya se soltó no queda nada que hacer con la ventana.
                weak.update(cx, |desktop, cx| desktop.window_closed(window, cx))
                    .ok();
            });
            let weak = cx.weak_entity();
            let displays = cx.observe_displays(move |event, cx| {
                // Lo mismo: sin escritorio no hay capas que poner.
                weak.update(cx, |desktop, cx| desktop.displays_changed(event, cx))
                    .ok();
            });
            Self {
                shell,
                surfaces: None,
                leftover: Vec::new(),
                search: None,
                backdrop: None,
                capturing: None,
                forgetting: None,
                returning: None,
                tries: 0,
                _subscriptions: [events, closed, displays],
            }
        });
        desktop.update(cx, |desktop, cx| desktop.raise(cx))?;
        Ok(desktop)
    }

    /// Pone la barra y la superficie de los paneles en la pantalla principal, y enseña en ellas
    /// lo que haya que enseñar.
    fn raise(&mut self, cx: &mut Context<Self>) -> Result<(), DesktopError> {
        let display = layers::main_display(cx).ok_or(DesktopError::NoDisplay)?;
        let bounds = display.bounds();
        let stage = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let display = display.id();
        // Dos barras no puede haber: lo que quede de las de antes, fuera.
        for old in self.leftover.drain(..) {
            layers::close(old, cx);
        }
        let bar_shell = self.shell.clone();
        let bar: AnyWindowHandle = cx
            .open_window(layers::bar(display, stage), move |_, cx| {
                cx.new(|cx| BarView::new(bar_shell, stage, cx))
            })
            .map_err(|error| DesktopError::Bar(format!("{error:#}")))?
            .into();
        let hanging_shell = self.shell.clone();
        let opened = cx.open_window(layers::hanging(display, stage), move |window, cx| {
            cx.new(|cx| HangingView::new(hanging_shell, stage, ORIGIN, Pace::Clock, window, cx))
        });
        let hanging = match opened {
            Ok(hanging) => hanging,
            Err(error) => {
                // Una barra sin dónde abrir sus paneles no sirve: fuera también.
                layers::close(bar, cx);
                return Err(DesktopError::Panels(format!("{error:#}")));
            }
        };
        self.surfaces = Some(Surfaces {
            display,
            stage,
            bar,
            hanging,
        });
        // Lo que se abrió o asomó mientras no había dónde enseñarlo.
        self.sync(cx);
        Ok(())
    }

    /// Se queda sin capas: lo abierto se cierra y la captura de la pantalla ya no vale.
    fn lower(&mut self, cx: &mut Context<Self>) {
        let Some(surfaces) = self.surfaces.take() else {
            return;
        };
        self.leftover
            .extend([surfaces.bar, surfaces.hanging.into()]);
        self.close_search(cx);
        self.backdrop = None;
        self.capturing = None;
        self.forgetting = None;
        self.shell.update(cx, |shell, cx| shell.close_panels(cx));
    }

    /// Vuelve a poner las capas, si faltan y hay dónde.
    fn come_back(&mut self, cx: &mut Context<Self>) {
        if self.surfaces.is_some() {
            return;
        }
        match self.raise(cx) {
            // Sin pantalla solo queda esperar: cuando haya una lo dice `displays_changed`.
            Ok(()) | Err(DesktopError::NoDisplay) => {}
            Err(error) => {
                eprintln!("linux-control-panel: {error}");
                self.return_later(cx);
            }
        }
    }

    /// Lo intenta otra vez dentro de un rato, cada vez más largo.
    fn return_later(&mut self, cx: &mut Context<Self>) {
        let wait = RETURN * 2_u32.pow(self.tries.min(RETURN_DOUBLINGS));
        self.tries = self.tries.saturating_add(1);
        self.returning = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            // Si el escritorio ya se soltó no queda nada que poner.
            this.update(cx, |desktop, cx| {
                // La espera es esta misma tarea, que ya acaba: se suelta sin cortarla.
                if let Some(waited) = desktop.returning.take() {
                    waited.detach();
                }
                desktop.come_back(cx);
            })
            .ok();
        }));
    }

    /// Se enchufó, se desenchufó o cambió una pantalla.
    fn displays_changed(&mut self, event: DisplayEvent, cx: &mut Context<Self>) {
        // Lo que se intentara con las pantallas de antes ya no cuenta.
        self.tries = 0;
        let ours = |surfaces: &Surfaces| DisplayEvent::Removed(surfaces.display) == event;
        if self.surfaces.as_ref().is_some_and(ours) {
            // Lo normal es que el compositor ya haya cerrado sus capas; si no, se quitan aquí.
            self.lower(cx);
            for old in self.leftover.drain(..) {
                layers::close(old, cx);
            }
        }
        self.come_back(cx);
    }

    /// Lo que hay que enseñar: el panel abierto y si asoma algo, un aviso o el volumen.
    fn wanted(&self, cx: &App) -> (Option<Panel>, bool) {
        let shell = self.shell.read(cx);
        (shell.open_panels().first().copied(), shell.peeks())
    }

    /// Enseña el panel abierto y lo que asoma, con la pantalla de detrás ya capturada, o recoge
    /// lo que sobre.
    fn sync(&mut self, cx: &mut Context<Self>) {
        if self.surfaces.is_none() {
            // Sin pantalla no hay dónde: se enseña al volver.
            return;
        }
        let (open, peeks) = self.wanted(cx);
        if open != Some(Panel::Spotlight) {
            self.close_search(cx);
        } else if !self.open_search(cx) {
            return;
        }
        if open.is_none() && !peeks {
            self.forget_later(cx);
            return;
        }
        self.forgetting = None;
        match self.backdrop.clone() {
            Some(behind) => self.present(behind, cx),
            None => self.capture(cx),
        }
    }

    /// Mira qué hay en pantalla, si no se sabe ya. Se hace antes de abrir, para que el panel no
    /// salga en su propio cristal, y en cuanto el puntero apunta, para no hacer esperar.
    fn capture(&mut self, cx: &mut Context<Self>) {
        if self.surfaces.is_none() || self.backdrop.is_some() || self.capturing.is_some() {
            return;
        }
        let screen = self.shell.read(cx).services().screen.clone();
        self.shell
            .update(cx, |shell, cx| shell.refresh_wallpaper(cx));
        self.capturing = Some(cx.spawn(async move |this, cx| {
            let shot = cx.background_spawn(async move { screen.snapshot() }).await;
            // Si el escritorio ya se soltó no queda nada que abrir.
            this.update(cx, |desktop, cx| desktop.captured(shot, cx))
                .ok();
        }));
    }

    fn captured(&mut self, shot: Result<RgbImage, ServiceError>, cx: &mut Context<Self>) {
        if let Some(capturing) = self.capturing.take() {
            capturing.detach();
        }
        let Some(stage) = self.surfaces.as_ref().map(|surfaces| surfaces.stage) else {
            // La pantalla se fue mientras se la miraba.
            return;
        };
        let behind = match shot {
            Ok(image) => {
                // La captura viene en px físicos; la barra, en lógicos.
                let scale = image.width() as f32 / stage.0.max(1.0);
                let bar = (BAR_HEIGHT * scale).round() as u32;
                Arc::new(screen::without_strip(image, bar))
            }
            Err(error) => {
                eprintln!(
                    "linux-control-panel: sin captura de pantalla, el cristal usa el fondo: {error}"
                );
                self.shell.read(cx).state().wallpaper.clone()
            }
        };
        self.backdrop = Some(behind.clone());
        match self.wanted(cx) {
            // El puntero apuntó y se fue sin abrir nada.
            (None, false) => self.forget_later(cx),
            _ => self.present(behind, cx),
        }
    }

    /// Lo de detrás del cristal ya se sabe: las superficies pintan lo suyo.
    fn present(&mut self, behind: Arc<RgbImage>, cx: &mut Context<Self>) {
        let Some(surfaces) = &self.surfaces else {
            return;
        };
        // Lo que asoma va en la superficie de los paneles, esté abierto lo que esté.
        // Si ya no existe es que el compositor la cerró: `window_closed` se ocupa.
        let shown = behind.clone();
        surfaces
            .hanging
            .update(cx, |view, _, cx| view.show(shown, cx))
            .ok();
        if let Some(search) = self.search {
            // Lo mismo si la que ya no existe es la del buscador.
            search.update(cx, |view, _, cx| view.show(behind, cx)).ok();
        }
    }

    /// Pone la superficie del buscador, si no está. Se hace en cuanto se pide, aunque la captura
    /// que le hace de cristal siga de camino: es la que coge el teclado, y hasta que existe, lo
    /// que se teclea va a la ventana de debajo. Dice si quedó puesta.
    fn open_search(&mut self, cx: &mut Context<Self>) -> bool {
        if self.search.is_some() {
            return true;
        }
        let Some(surfaces) = &self.surfaces else {
            return false;
        };
        let (shell, stage, behind) = (self.shell.clone(), surfaces.stage, self.backdrop.clone());
        let opened = cx.open_window(
            layers::search(surfaces.display, stage),
            move |window, cx| {
                cx.new(|cx| SearchView::new(shell, behind, stage, ORIGIN, window, cx))
            },
        );
        match opened {
            Ok(search) => self.search = Some(search),
            Err(error) => {
                eprintln!("linux-control-panel: no se pudo abrir el buscador: {error:#}");
                self.shell.update(cx, |shell, cx| shell.close_panels(cx));
            }
        }
        self.search.is_some()
    }

    fn close_search(&mut self, cx: &mut Context<Self>) {
        if let Some(search) = self.search.take() {
            // Puede pedirlo la propia superficie, al pulsar fuera.
            layers::close(search.into(), cx);
        }
    }

    /// En pantalla hay otro espacio de trabajo: la captura, hecha o a medias, era del anterior.
    fn moved(&mut self) {
        self.backdrop = None;
        self.capturing = None;
        self.forgetting = None;
    }

    /// Tira la captura dentro de un momento, si para entonces no se ha abierto nada.
    fn forget_later(&mut self, cx: &mut Context<Self>) {
        self.forgetting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LINGER).await;
            // Si el escritorio ya se soltó no queda nada que tirar.
            this.update(cx, |desktop, _| desktop.backdrop = None).ok();
        }));
    }

    fn window_closed(&mut self, window: WindowId, cx: &mut Context<Self>) {
        self.leftover.retain(|old| old.window_id() != window);
        if self
            .search
            .is_some_and(|search| search.window_id() == window)
        {
            self.search = None;
            self.shell.update(cx, |shell, cx| shell.close_panels(cx));
            return;
        }
        let ours = |surfaces: &Surfaces| {
            surfaces.bar.window_id() == window || surfaces.hanging.window_id() == window
        };
        if self.surfaces.as_ref().is_some_and(ours) {
            // La cerró el compositor: se fue su pantalla. El escritorio sigue, sin capas, y las
            // repone cuando haya dónde. Por si la hay ya (otro monitor), se intenta enseguida.
            self.lower(cx);
            self.return_later(cx);
        }
    }
}
