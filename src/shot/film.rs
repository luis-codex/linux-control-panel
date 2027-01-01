//! El movimiento, fotograma a fotograma: la barra y la superficie de los paneles de verdad,
//! abriendo y cerrando con un reloj fijo. Es la forma de mirarlo sin pantalla.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use gpui::{
    AppContext as _, Context, Entity, HeadlessAppContext, Render, Window, div, img, prelude::*, px,
    size,
};
use image::{RgbImage, RgbaImage};
use linux_control_panel::domain::detail::Detail;
use linux_control_panel::domain::layout::{self, BAR_HEIGHT, Control, HAZE_PAD, Rect};
use linux_control_panel::domain::memory::{MemoryNotifications, demo};
use linux_control_panel::domain::settings::Settings;
use linux_control_panel::domain::sound::{GLANCE, Nudge};
use linux_control_panel::domain::theme::Appearance;
use linux_control_panel::domain::wallpaper;
use linux_control_panel::ui::desktop::{HangingView, Pace};
use linux_control_panel::ui::menu_bar::BarView;
use linux_control_panel::ui::shared::scene::Scene;
use linux_control_panel::ui::shell::{Mode, Panel, Services, Shell, State};
use linux_control_panel::ui::system_menu;

/// Segundos entre fotogramas: una pantalla de 100 Hz.
const STEP: f32 = 0.01;
/// Los fotogramas que se guardan de cada movimiento: a los 0, 20, 40, 60, 90, 130, 200 y 300 ms.
const PICKS: [usize; 8] = [0, 2, 4, 6, 9, 13, 20, 30];
/// Ancho de cada fotograma en la hoja, en px.
const CELL: f32 = 300.0;
/// Lo que tarda el escritorio en leer un aviso recién llegado, con margen.
const ARRIVE: Duration = Duration::from_millis(200);
/// Alto del recorte de las filas de un detalle, en px lógicos: cabe el más largo.
const DETAIL_CROP: f32 = 372.0;
/// Alto del recorte de las filas de los avisos: caben dos asomando y el centro con dos.
const NOTICES_CROP: f32 = 250.0;

/// Lo más que puede tardar un fotograma en pintarse sin que se note: una pantalla de 100 Hz pide
/// uno cada 10 ms, y el que llega tarde repite el anterior.
const BUDGET: Duration = Duration::from_millis(10);

/// Lo que tardó en pintarse cada fotograma de un movimiento.
pub struct Timing {
    pub act: String,
    pub paints: Vec<Duration>,
}

/// Lo que sale de filmar: las hojas de fotogramas, lo que tardó cada uno y la escala a la que
/// se pintó todo.
pub struct Film {
    pub pages: Vec<RgbaImage>,
    pub timings: Vec<Timing>,
    pub scale: f32,
}

/// Lo que se le pide al escritorio antes de cada fila de fotogramas.
#[derive(Clone, Copy)]
enum Act {
    Open(Panel),
    Close,
    /// Abre el detalle de un control del panel, o vuelve a los controles.
    Detail(Option<Detail>),
    /// Despliega las redes que el sistema no conoce.
    Fold,
    /// Llega el aviso que hace ese número entre los de `demo::arriving`.
    Notify(usize),
    /// El usuario quita el aviso que lleva ese número.
    Dismiss(u32),
    /// Se pulsa el interruptor de un control.
    Flip(Control),
    /// Se silencia el sonido, o deja de estarlo.
    Mute,
    /// Un toque a la tecla de subir el volumen, con todo cerrado.
    Nudge,
    /// Pasa el momento que el volumen se queda asomando.
    Rest,
}

impl Act {
    fn name(self) -> String {
        match self {
            Self::Open(Panel::ControlCenter) => "abrir el panel de control".to_string(),
            Self::Open(Panel::SystemMenu) => "abrir el menú del sistema".to_string(),
            Self::Open(Panel::Workspaces) => "abrir los espacios".to_string(),
            Self::Open(Panel::Notifications) => "abrir el centro de avisos".to_string(),
            Self::Open(Panel::Spotlight) => "abrir el buscador".to_string(),
            Self::Open(Panel::Monitor) => "abrir el monitor".to_string(),
            Self::Close => "cerrar".to_string(),
            Self::Detail(Some(detail)) => format!("abrir el detalle ({detail:?})"),
            Self::Detail(None) => "volver a los controles".to_string(),
            Self::Fold => "desplegar las otras redes".to_string(),
            Self::Notify(_) => "llega un aviso".to_string(),
            Self::Dismiss(_) => "quitar un aviso".to_string(),
            Self::Flip(control) => format!("pulsar un interruptor ({control:?})"),
            Self::Mute => "silenciar".to_string(),
            Self::Nudge => "tocar la tecla del volumen".to_string(),
            Self::Rest => "irse el volumen que asomaba".to_string(),
        }
    }
}

/// Los tiempos de cada movimiento, para leer: el fotograma más lento, la mediana y los que no
/// llegarían a tiempo a una pantalla de 100 Hz, con lo que tardó cada uno. `scale` es la escala
/// a la que se pintó: el cristal cuesta según los puntos, que van con su cuadrado.
pub fn report(timings: &[Timing], scale: f32) -> String {
    let ms = |time: &Duration| time.as_secs_f32() * 1000.0;
    let mut text = format!(
        "Lo que tarda en pintarse cada fotograma de un movimiento, en ms, sin contar la GPU.\n\
         Una pantalla de 100 Hz pide uno cada 10 ms: el que tarda más se ve como un tirón.\n\
         Pintado a escala {scale}: {:.0} veces los puntos de una pantalla igual de escala 1.\n\
         El primer fotograma de cada movimiento lleva además fabricar lo que haga falta para\n\
         empezarlo; al abrir, todo el cristal.\n\n",
        scale * scale,
    );
    for timing in timings {
        let mut sorted = timing.paints.clone();
        sorted.sort();
        let median = sorted.get(sorted.len() / 2).map_or(0.0, ms);
        let worst = sorted.last().map_or(0.0, ms);
        let late: Vec<String> = timing
            .paints
            .iter()
            .enumerate()
            .filter(|(_, time)| **time > BUDGET)
            .map(|(frame, time)| format!("n.º {frame}: {:.0}", ms(time)))
            .collect();
        // Escribir en un String no falla.
        let _ = writeln!(
            text,
            "{:<34} peor {worst:>6.1}   mediana {median:>5.1}   tarde {} de {}{}",
            timing.act,
            late.len(),
            timing.paints.len(),
            if late.is_empty() {
                String::new()
            } else {
                format!("   ({})", late.join(", "))
            },
        );
    }
    text
}

/// El escritorio de mentira: el fondo, la barra y la superficie de los paneles, como en pantalla.
struct Stage {
    wallpaper: Arc<RgbImage>,
    stage: (f32, f32),
    scene: Option<Scene>,
    bar: Entity<BarView>,
    hanging: Entity<HangingView>,
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let scale = window.scale_factor();
        let background =
            Scene::ensure(&mut self.scene, &self.wallpaper, self.stage, scale, window).background();
        let (width, height) = self.stage;
        let band = |top: f32, height: f32| {
            div()
                .absolute()
                .left_0()
                .top(px(top))
                .w(px(width))
                .h(px(height))
        };
        div()
            .size_full()
            .relative()
            .child(img(background).absolute().top_0().left_0().size_full())
            .child(band(0.0, BAR_HEIGHT).child(self.bar.clone()))
            .child(band(BAR_HEIGHT, height - BAR_HEIGHT).child(self.hanging.clone()))
    }
}

/// Cuatro hojas y lo que tardó en pintarse cada fotograma. La primera, con dos filas por cada
/// pieza que cuelga de la barra: cómo aparece y cómo se va. La segunda, con el panel de control entre sus controles y el detalle de uno. La
/// tercera, con los avisos: cómo asoman, cómo se hacen sitio y cómo los recoge su centro. La
/// cuarta, con los controles que cambian: un interruptor, el volumen y el interruptor de un
/// detalle; y el volumen que asoma con un toque a su tecla.
pub fn strips(
    cx: &mut HeadlessAppContext,
    (width, height): (u32, u32),
    wallpaper: Arc<RgbImage>,
) -> Result<Film> {
    let stage = (width as f32, height as f32);
    let mut services = Services::demo(wallpaper.clone(), Settings::default(), Appearance::Dark);
    // Un aviso ya guardado, con el número 1; los que lleguen llevarán el 2 y el 3.
    let kept = demo::notices().into_iter().take(1).collect();
    let feed = Arc::new(MemoryNotifications::new(kept));
    services.notifications = feed.clone();
    let arriving = demo::arriving();
    let (state, _) = State::read(&services);
    let shell = cx.update(|cx| cx.new(|cx| Shell::new(services, state, Mode::Desktop, cx)));
    let hanging_slot = Arc::new(std::sync::Mutex::new(None));
    let (view_shell, view_wallpaper, slot) =
        (shell.clone(), wallpaper.clone(), hanging_slot.clone());
    let window = cx.open_window(size(px(stage.0), px(stage.1)), move |window, cx| {
        let bar_shell = view_shell.clone();
        let bar = cx.new(|cx| BarView::new(bar_shell, stage, cx));
        let hanging = cx.new(|cx| {
            let origin = (0.0, BAR_HEIGHT);
            HangingView::new(view_shell, stage, origin, Pace::Fixed(STEP), window, cx)
        });
        if let Ok(mut slot) = slot.lock() {
            *slot = Some(hanging.clone());
        }
        cx.new(|_| Stage {
            wallpaper: view_wallpaper,
            stage,
            scene: None,
            bar,
            hanging,
        })
    })?;
    let hanging = hanging_slot
        .lock()
        .ok()
        .and_then(|mut slot| slot.take())
        .ok_or_else(|| anyhow::anyhow!("la superficie de los paneles no se creó"))?;
    // En el escritorio lo que hay en pantalla llega ya del tamaño de la pantalla. Aquí se lleva a
    // él una vez, antes de medir: si no, cada apertura cargaría con ampliarlo.
    let behind = {
        let scale = cx.update_window(window.into(), |_, window, _| window.scale_factor())?;
        let physical = |length: u32| (length as f32 * scale).round().max(1.0) as u32;
        Arc::new(wallpaper::cover(
            &wallpaper,
            physical(width),
            physical(height),
        ))
    };
    // Y un fotograma sin medir, con el fondo ya puesto.
    cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))?;
    let layout = layout::layout(stage.0, stage.1);
    let (menu, spaces) = cx.update(|cx| {
        let shell = shell.read(cx);
        let spaces = layout.spaces(shell.state().workspaces.list().len());
        (layout.menu(&system_menu::lines(shell)), spaces.sheet)
    });
    let detail = Rect {
        height: DETAIL_CROP,
        ..layout.panel
    };
    let notices = Rect {
        height: NOTICES_CROP,
        ..layout.panel
    };
    let hud = layout.hud().capsule;
    // Cada fila, con la hoja en la que va y lo que se recorta de ella.
    let acts = [
        (Act::Open(Panel::ControlCenter), 0, layout.panel),
        // Un interruptor se apaga y se enciende; el sonido se silencia y vuelve.
        (Act::Flip(Control::Bluetooth), 3, layout.panel),
        (Act::Flip(Control::Bluetooth), 3, layout.panel),
        (Act::Mute, 3, layout.panel),
        (Act::Mute, 3, layout.panel),
        (Act::Detail(Some(Detail::Wifi)), 1, detail),
        // El interruptor del detalle, con sus renglones, que se van y vuelven.
        (Act::Flip(Control::Wifi), 3, detail),
        (Act::Flip(Control::Wifi), 3, detail),
        (Act::Fold, 1, detail),
        (Act::Detail(None), 1, detail),
        (Act::Detail(Some(Detail::Sound)), 1, detail),
        (Act::Detail(None), 1, detail),
        (Act::Close, 0, layout.panel),
        (Act::Open(Panel::SystemMenu), 0, menu),
        (Act::Close, 0, menu),
        (Act::Open(Panel::Workspaces), 0, spaces),
        (Act::Close, 0, spaces),
        // Llega uno; llega otro y el primero le hace sitio; se quita el de arriba y el otro
        // sube; el centro recoge el que asomaba; se quita uno de los guardados; se cierra.
        (Act::Notify(0), 2, notices),
        (Act::Notify(1), 2, notices),
        (Act::Dismiss(3), 2, notices),
        (Act::Open(Panel::Notifications), 2, notices),
        (Act::Dismiss(2), 2, notices),
        (Act::Close, 2, notices),
        // Con todo cerrado, un toque a la tecla del volumen lo hace asomar; con otro, lo lleno de
        // su pista va al nuevo valor; pasado su momento, se va.
        (Act::Nudge, 3, hud),
        (Act::Nudge, 3, hud),
        (Act::Rest, 3, hud),
    ];
    let mut frames = Vec::new();
    let mut scale = 1.0;
    let mut rows = Vec::new();
    let mut timings = Vec::new();
    for (act, page, body) in acts {
        // El primer fotograma cuenta desde que se pide el movimiento: lleva lo que tarda en
        // fabricarse lo que haga falta para empezarlo.
        let mut started = Instant::now();
        cx.update(|cx| {
            shell.update(cx, |shell, cx| match act {
                Act::Open(panel) => shell.toggle_panel(panel, cx),
                Act::Close => shell.close_panels(cx),
                Act::Detail(detail) => shell.show_detail(detail, cx),
                Act::Fold => shell.fold_others(cx),
                Act::Dismiss(id) => shell.dismiss_notice(id, cx),
                Act::Flip(control) => shell.flip(control, cx),
                Act::Mute => shell.toggle_mute(cx),
                Act::Nudge => shell.nudge_volume(Nudge::Up, cx),
                // El reloj lo mueve quien filma, más abajo.
                Act::Rest => {}
                Act::Notify(index) => {
                    if let Some(message) = arriving.get(index) {
                        feed.post(message.clone());
                    }
                }
            });
        });
        if matches!(act, Act::Notify(_)) {
            // Los avisos se leen un momento después de llegar.
            cx.run_until_parked();
            cx.advance_clock(ARRIVE);
            cx.run_until_parked();
        }
        if matches!(act, Act::Rest) {
            cx.run_until_parked();
            cx.advance_clock(GLANCE);
        }
        if matches!(act, Act::Open(_) | Act::Notify(_) | Act::Nudge) {
            // Como en el escritorio: al abrir, o al asomar algo, llega lo que hay en pantalla.
            cx.update(|cx| hanging.update(cx, |view, cx| view.show(behind.clone(), cx)));
        }
        cx.run_until_parked();
        let mut paints = Vec::new();
        for frame in 0..=PICKS[PICKS.len() - 1] {
            cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))?;
            paints.push(started.elapsed());
            if PICKS.contains(&frame) {
                let shot = cx.capture_screenshot(window.into())?;
                scale = shot.width() as f32 / stage.0;
                frames.push(shot);
            }
            // Guardar la captura no es pintar: el siguiente fotograma cuenta desde aquí.
            started = Instant::now();
        }
        // La fila se monta ya y sus capturas se sueltan: a escala 2 cada una pesa 33 MB, y
        // guardarlas todas hasta el final eran varios GB.
        let strip = super::sheet(
            &frames,
            scale,
            around(body, stage),
            CELL,
            PICKS.len() as u32,
        );
        frames.clear();
        rows.push((page, strip));
        timings.push(Timing {
            act: act.name(),
            paints,
        });
    }
    // Cada fila lleva su recorte; todas se ponen al mismo ancho de celda.
    let pages = [0, 1, 2, 3].map(|page| {
        let strips: Vec<&RgbaImage> = rows
            .iter()
            .filter(|(of, _)| *of == page)
            .map(|(_, strip)| strip)
            .collect();
        let width = strips.iter().map(|strip| strip.width()).max().unwrap_or(1);
        let height: u32 = strips.iter().map(|strip| strip.height() + super::GAP).sum();
        let mut sheet =
            RgbaImage::from_pixel(width, height.max(1), image::Rgba([255, 255, 255, 255]));
        let mut top = 0;
        for strip in strips {
            image::imageops::replace(&mut sheet, strip, 0, i64::from(top));
            top += strip.height() + super::GAP;
        }
        sheet
    });
    Ok(Film {
        pages: pages.into(),
        timings,
        scale,
    })
}

/// El panel con la barra de la que cuelga y el desenfoque que lo rodea, sin salirse de la
/// pantalla.
fn around(body: Rect, stage: (f32, f32)) -> Rect {
    let pad = HAZE_PAD + 16.0;
    let left = (body.x - pad).max(0.0);
    let right = (body.right() + pad).min(stage.0);
    Rect {
        x: left,
        y: 0.0,
        width: right - left,
        height: (body.bottom() + pad).min(stage.1),
    }
}
