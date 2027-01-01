//! Capturas sin pantalla: GPUI pinta la demostración en una textura y se guarda como PNG.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context as _, Result};
use gpui::{AnyWindowHandle, AppContext as _, HeadlessAppContext, px, size};
use image::imageops::{self, FilterType};
use image::{RgbImage, Rgba, RgbaImage};
use linux_control_panel::domain::detail::Detail;
use linux_control_panel::domain::layout::{self, Rect};
use linux_control_panel::domain::memory::{MemoryNotifications, demo};
use linux_control_panel::domain::settings::Settings;
use linux_control_panel::domain::sound::{GLANCE, Nudge};
use linux_control_panel::domain::theme::{Appearance, BarStyle, ThemeKind};
use linux_control_panel::ui::demo::DemoView;
use linux_control_panel::ui::shell::{Mode, Panel, Services, Shell, State};
use linux_control_panel::ui::{monitor, notifications, system_menu};

mod film;
mod voice;

/// Aire alrededor de cada pieza en los recortes, en px lógicos: deja ver la sombra.
const MARGIN: f32 = 24.0;
const GAP: u32 = 8;
/// Los detalles que se capturan de cada tema y modo: el del Wi-Fi también con las otras redes
/// desplegadas.
const DETAILS: [(Detail, bool); 5] = [
    (Detail::Wifi, false),
    (Detail::Wifi, true),
    (Detail::Bluetooth, false),
    (Detail::Sound, false),
    (Detail::Capture, false),
];
/// Alto del recorte de un detalle, en px lógicos: cabe el más largo de la demostración.
const DETAIL_CROP: f32 = 484.0;
/// Lo que tarda el escritorio en leer un aviso recién llegado, con margen.
const ARRIVE: Duration = Duration::from_millis(200);

/// Pinta la ventana con todo lo pendiente ya hecho y la captura, a su tamaño lógico (`size`): el
/// de una pantalla a escala 1, que es al que se guarda todo. La ventana de pruebas de GPUI pinta
/// a 2x, y guardar así las decenas de capturas de una pasada eran más de 1 GB.
fn snap(
    cx: &mut HeadlessAppContext,
    window: AnyWindowHandle,
    (width, height): (u32, u32),
) -> Result<RgbaImage> {
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))?;
    let shot = cx.capture_screenshot(window)?;
    if shot.dimensions() == (width, height) {
        return Ok(shot);
    }
    Ok(imageops::resize(&shot, width, height, FilterType::Triangle))
}

/// Guarda una captura por tema y modo, y hojas que los ponen juntos. Devuelve lo que escribió.
pub fn capture_all(
    folder: &Path,
    (width, height): (u32, u32),
    wallpaper: Arc<RgbImage>,
) -> Result<Vec<PathBuf>> {
    fs::create_dir_all(folder).with_context(|| format!("no se pudo crear {}", folder.display()))?;
    let text_system = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text_system,
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    // Una captura por tema y modo, con la barra sin fondo, y otra igual con la barra con fondo.
    let mut frames = Vec::new();
    let mut backed = Vec::new();
    let mut details = Vec::new();
    // El centro de notificaciones con lo que guarda y, aparte, dos avisos recién llegados.
    let mut notices = Vec::new();
    let mut unfolded = Vec::new();
    let mut banners = Vec::new();
    let layout = layout::layout(width as f32, height as f32).staged();
    // Lo que ocupa el centro de notificaciones con su grupo desplegado, que es como más ocupa.
    let mut center = layout.panel;
    // El monitor del equipo, colgado de sus cifras, y lo que ocupa.
    let mut monitors = Vec::new();
    let mut monitor_at = layout.panel;
    // El volumen que asoma al tocar sus teclas.
    let mut huds = Vec::new();
    // El dictado y la reunión en marcha.
    let mut voices = Vec::new();
    let mut saved = Vec::new();
    let mut rows = 0;
    let mut menu = Vec::new();
    let mut spaces = 0;
    for theme in ThemeKind::ALL {
        for appearance in Appearance::ALL {
            for menu_bar in BarStyle::ALL {
                let settings = Settings {
                    theme,
                    menu_bar,
                    ..Settings::default()
                };
                let mut services = Services::demo(wallpaper.clone(), settings, appearance);
                // Los avisos se dan a mano: así se hace llegar alguno con todo ya en marcha.
                let feed = Arc::new(MemoryNotifications::new(demo::notices()));
                services.notifications = feed.clone();
                let hex = voice::hex();
                services.voice = hex.clone();
                let (state, _) = State::read(&services);
                let shell =
                    cx.update(|cx| cx.new(|cx| Shell::new(services, state, Mode::Demo, cx)));
                (rows, menu, spaces) = cx.update(|cx| {
                    let shell = shell.read(cx);
                    (
                        shell.hits().len(),
                        system_menu::lines(shell),
                        shell.state().workspaces.list().len(),
                    )
                });
                let view_shell = shell.clone();
                let window: AnyWindowHandle = cx
                    .open_window(
                        size(px(width as f32), px(height as f32)),
                        move |window, cx| cx.new(|cx| DemoView::new(view_shell, window, cx)),
                    )?
                    .into();
                let frame = snap(&mut cx, window, (width, height))?;
                if menu_bar != BarStyle::WithBackground {
                    voices.extend(voice::frames(
                        &mut cx,
                        &shell,
                        &hex,
                        window,
                        (width, height),
                    )?);
                    for (detail, unfolded) in DETAILS {
                        cx.update(|cx| {
                            shell.update(cx, |shell, cx| {
                                shell.show_detail(Some(detail), cx);
                                if unfolded {
                                    shell.fold_others(cx);
                                }
                            });
                        });
                        details.push(snap(&mut cx, window, (width, height))?);
                    }
                    // El centro de notificaciones va en la columna del panel de control: se
                    // captura sin él.
                    cx.update(|cx| {
                        shell.update(cx, |shell, cx| {
                            shell.show_detail(None, cx);
                            shell.toggle_panel(Panel::ControlCenter, cx);
                            shell.toggle_panel(Panel::Notifications, cx);
                        });
                    });
                    notices.push(snap(&mut cx, window, (width, height))?);
                    // Y con el grupo de la demostración desplegado, que ocupa más.
                    center = cx.update(|cx| {
                        shell.update(cx, |shell, cx| {
                            shell.unfold_group(demo::GROUPED, true, cx);
                            notifications::body(shell, &layout)
                        })
                    });
                    unfolded.push(snap(&mut cx, window, (width, height))?);
                    cx.update(|cx| {
                        shell.update(cx, |shell, cx| {
                            shell.toggle_panel(Panel::Notifications, cx);
                            shell.toggle_panel(Panel::Monitor, cx);
                        });
                    });
                    monitors.push(snap(&mut cx, window, (width, height))?);
                    monitor_at = cx.update(|cx| {
                        shell.update(cx, |shell, cx| {
                            let body = monitor::body(shell, &layout);
                            shell.toggle_panel(Panel::Monitor, cx);
                            body
                        })
                    });
                    // Con todo cerrado, un toque a las teclas del volumen; antes de seguir se le
                    // deja irse.
                    cx.update(|cx| {
                        shell.update(cx, |shell, cx| shell.nudge_volume(Nudge::Up, cx));
                    });
                    huds.push(snap(&mut cx, window, (width, height))?);
                    cx.advance_clock(GLANCE + ARRIVE);
                    for message in demo::arriving() {
                        feed.post(message);
                    }
                    cx.advance_clock(ARRIVE);
                    banners.push(snap(&mut cx, window, (width, height))?);
                }
                cx.update_window(window, |_, window, _| window.remove_window())?;
                cx.run_until_parked();
                if menu_bar == BarStyle::WithBackground {
                    backed.push(frame);
                    continue;
                }
                let path = folder.join(format!("{}-{}.png", theme.slug(), appearance.slug()));
                frame
                    .save(&path)
                    .with_context(|| format!("no se pudo guardar {}", path.display()))?;
                saved.push(path);
                frames.push(frame);
            }
        }
    }
    // Las barras, de dos en dos: sin fondo y con fondo.
    let bars: Vec<RgbaImage> = frames
        .iter()
        .zip(&backed)
        .flat_map(|(bare, backed)| [bare.clone(), backed.clone()])
        .collect();
    // Las capturas ya vienen a tamaño lógico.
    let scale = 1.0;
    notices.extend(unfolded);
    notices.extend(banners);
    let spotlight = layout.spotlight(rows);
    let menu = layout.menu(&menu);
    let spaces = layout.spaces(spaces).sheet;
    let detail = Rect {
        height: DETAIL_CROP,
        ..layout.panel
    };
    let hud = layout.hud().capsule;
    let sheets = [
        (
            "volumen.png",
            sheet(&huds, scale, grown(hud), hud.width + 2.0 * MARGIN, 4),
        ),
        (
            "voz.png",
            sheet(&voices, scale, voice::area(&layout), voice::CROP, 4),
        ),
        (
            "detalles.png",
            sheet(
                &details,
                scale,
                grown(detail),
                detail.width + 2.0 * MARGIN,
                DETAILS.len() as u32,
            ),
        ),
        (
            "notificaciones.png",
            sheet(
                &notices,
                scale,
                grown(center),
                center.width + 2.0 * MARGIN,
                4,
            ),
        ),
        (
            "monitor.png",
            sheet(
                &monitors,
                scale,
                grown(monitor_at),
                monitor_at.width + 2.0 * MARGIN,
                4,
            ),
        ),
        (
            "todo.png",
            sheet(&frames, scale, layout.stage, width as f32 / 2.0, 2),
        ),
        (
            "barra.png",
            sheet(&bars, scale, below(layout.bar), width as f32, 1),
        ),
        (
            "paneles.png",
            sheet(
                &frames,
                scale,
                grown(layout.panel),
                layout.panel.width + 2.0 * MARGIN,
                4,
            ),
        ),
        (
            "spotlight.png",
            sheet(
                &frames,
                scale,
                grown(spotlight),
                spotlight.width + 2.0 * MARGIN,
                2,
            ),
        ),
        (
            "menu.png",
            sheet(&frames, scale, grown(menu), menu.width + 2.0 * MARGIN, 4),
        ),
        (
            "espacios.png",
            sheet(
                &frames,
                scale,
                grown(spaces),
                spaces.width + 2.0 * MARGIN,
                2,
            ),
        ),
    ];
    for (name, image) in sheets {
        let path = folder.join(name);
        image
            .save(&path)
            .with_context(|| format!("no se pudo guardar {}", path.display()))?;
        saved.push(path);
    }
    let film = film::strips(&mut cx, (width, height), wallpaper)?;
    let names = [
        "movimiento.png",
        "movimiento-detalle.png",
        "movimiento-avisos.png",
        "movimiento-controles.png",
    ];
    for (name, page) in names.into_iter().zip(film.pages) {
        let path = folder.join(name);
        page.save(&path)
            .with_context(|| format!("no se pudo guardar {}", path.display()))?;
        saved.push(path);
    }
    let path = folder.join("movimiento.txt");
    fs::write(&path, film::report(&film.timings, film.scale))
        .with_context(|| format!("no se pudo guardar {}", path.display()))?;
    saved.push(path);
    Ok(saved)
}

/// La barra con algo de lo que tiene debajo.
fn below(bar: Rect) -> Rect {
    Rect {
        height: bar.height + MARGIN,
        ..bar
    }
}

fn grown(rect: Rect) -> Rect {
    Rect {
        x: rect.x - MARGIN,
        y: rect.y - MARGIN,
        width: rect.width + 2.0 * MARGIN,
        height: rect.height + 2.0 * MARGIN,
    }
}

/// Recorta `area` (en px lógicos) de cada captura, la lleva a `cell_width` px de ancho y las
/// coloca en `columns` columnas. El orden es el de las capturas: Liquid Glass claro y oscuro,
/// luego Vibrancy claro y oscuro.
fn sheet(frames: &[RgbaImage], scale: f32, area: Rect, cell_width: f32, columns: u32) -> RgbaImage {
    let cell_size = (
        cell_width.round().max(1.0) as u32,
        (cell_width * area.height / area.width).round().max(1.0) as u32,
    );
    let cells: Vec<RgbaImage> = frames
        .iter()
        .map(|frame| {
            let physical = |length: f32| (length.max(0.0) * scale).round() as u32;
            let (left, top) = (
                physical(area.x).min(frame.width()),
                physical(area.y).min(frame.height()),
            );
            let crop_width = physical(area.width).min(frame.width() - left);
            let crop_height = physical(area.height).min(frame.height() - top);
            let crop = imageops::crop_imm(frame, left, top, crop_width, crop_height).to_image();
            imageops::resize(&crop, cell_size.0, cell_size.1, FilterType::Triangle)
        })
        .collect();
    let rows = (cells.len() as u32).div_ceil(columns).max(1);
    let mut page = RgbaImage::from_pixel(
        columns * cell_size.0 + (columns - 1) * GAP,
        rows * cell_size.1 + (rows - 1) * GAP,
        Rgba([255, 255, 255, 255]),
    );
    for (index, cell) in cells.iter().enumerate() {
        let (column, row) = (index as u32 % columns, index as u32 / columns);
        imageops::replace(
            &mut page,
            cell,
            i64::from(column * (cell_size.0 + GAP)),
            i64::from(row * (cell_size.1 + GAP)),
        );
    }
    page
}
