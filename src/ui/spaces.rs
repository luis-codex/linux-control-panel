//! La vista de los espacios de trabajo: una miniatura por espacio, con sus ventanas en su sitio.
//! Cuelga del indicador de la barra; pulsar una miniatura lleva a ese espacio.
//!
//! Cada ventana enseña su imagen de verdad: el compositor las entrega también de los espacios
//! que no están en pantalla. De la que no llega se enseña una placa con el icono de su
//! aplicación.

use std::sync::Arc;

use gpui::{
    AnyElement, App, ClickEvent, Div, Entity, FontWeight, ObjectFit, RenderImage, SharedString,
    Stateful, Window, div, img, prelude::*, px,
};

use crate::domain::launcher::{self, AppEntry};
use crate::domain::layout::{self, Layout, Rect, SPACE_RADIUS, SPACES_LABEL, SPACES_RADIUS};
use crate::domain::previews::Album;
use crate::domain::theme::{Appearance, Color, Tokens};
use crate::domain::workspaces::{WindowBox, Workspace};
use crate::ui::shared::scene::Scene;
use crate::ui::shared::widgets::{PRESSED, glass, paint};
use crate::ui::shell::Shell;

/// Separación entre una miniatura y el aro que la marca. El aro mide 2 px.
const RING_GAP: f32 = 3.0;
/// Radio de una ventana dentro de la miniatura.
const WINDOW_RADIUS: f32 = 3.0;
/// El icono de una ventana sin imagen: qué parte de su lado corto ocupa, y su lado menor y mayor.
const ICON: (f32, f32, f32) = (0.46, 8.0, 26.0);

/// Relleno y canto de una ventana sin imagen: una placa casi opaca, como la ventana que es; el
/// fondo de pantalla se ve en los huecos.
fn window_paint(appearance: Appearance) -> (Color, Color) {
    match appearance {
        Appearance::Dark => (
            Color::hex(0x2a_2a_2e).with_alpha(0.92),
            Color::WHITE.with_alpha(0.18),
        ),
        Appearance::Light => (
            Color::hex(0xf6_f6_f8).with_alpha(0.94),
            Color::BLACK.with_alpha(0.14),
        ),
    }
}

/// El canto de una ventana con imagen: un filo que la separa del fondo y de la de al lado sin
/// taparle nada.
fn window_edge(appearance: Appearance) -> Color {
    match appearance {
        Appearance::Dark => Color::WHITE.with_alpha(0.14),
        Appearance::Light => Color::BLACK.with_alpha(0.12),
    }
}

/// Lo que comparten todas las miniaturas de la vista.
struct Board<'a> {
    sheet: Rect,
    stage: Rect,
    apps: &'a [AppEntry],
    album: &'a Album,
    tokens: &'a Tokens,
    handle: &'a Entity<Shell>,
    wallpaper: &'a Arc<RenderImage>,
}

/// La vista, en su sitio de una pantalla `layout`. `scene` pone su cristal, el fondo de
/// pantalla en pequeño y las imágenes de las ventanas a su tamaño.
pub fn render(
    shell: &Shell,
    handle: &Entity<Shell>,
    tokens: &Tokens,
    layout: &Layout,
    scene: &mut Scene,
) -> Stateful<Div> {
    let state = shell.state();
    let spaces = &state.workspaces;
    let place = layout.spaces(spaces.list().len());
    let image = scene.sheet(tokens, place.sheet, SPACES_RADIUS);
    let thumb = place.thumbs.first().copied().unwrap_or(place.sheet);
    let wallpaper = scene.miniature(&state.wallpaper_small, thumb);
    let board = Board {
        sheet: place.sheet,
        stage: layout.stage,
        apps: &state.apps,
        album: shell.previews(),
        tokens,
        handle,
        wallpaper: &wallpaper,
    };
    let miniatures: Vec<_> = spaces
        .list()
        .iter()
        .zip(&place.thumbs)
        .map(|(space, thumb)| miniature(&board, scene, space, spaces.is_active(space.id), *thumb))
        .collect();
    glass(place.sheet, SPACES_RADIUS, image, tokens.shadow)
        .id("spaces")
        .debug_selector(|| "spaces".to_string())
        .occlude()
        .children(miniatures)
}

/// Un espacio en pequeño: el fondo, sus ventanas y, debajo, su nombre. El que está en pantalla
/// lleva un aro del color de acento; los demás, uno tenue con el puntero encima.
fn miniature(
    board: &Board,
    scene: &mut Scene,
    space: &Workspace,
    active: bool,
    thumb: Rect,
) -> Stateful<Div> {
    let Board {
        sheet,
        stage,
        apps,
        album,
        tokens,
        handle,
        wallpaper,
    } = *board;
    let id = space.id;
    let group: SharedString = format!("space-{id}").into();
    // De atrás adelante, que es como vienen: la que tapa a otra se pinta después.
    let windows: Vec<AnyElement> = space
        .windows
        .iter()
        .enumerate()
        .filter_map(|(index, window)| {
            let seen = layout::miniature(window.rect, stage, thumb)?.snapped(scene.scale());
            let rect = seen.place;
            let place = div()
                .absolute()
                .left(px(rect.x - thumb.x))
                .top(px(rect.y - thumb.y))
                .w(px(rect.width))
                .h(px(rect.height));
            Some(match album.get(&window.id) {
                Some(preview) => {
                    let image = scene.window(&window.id, preview, seen);
                    window_picture(place, image, rect, tokens)
                        .debug_selector(move || format!("space-{id}-picture-{index}"))
                        .into_any_element()
                }
                None => window_card(place, window, rect, apps, tokens)
                    .debug_selector(move || format!("space-{id}-plate-{index}"))
                    .into_any_element(),
            })
        })
        .collect();
    let (ink, weight, ring) = if active {
        (tokens.label, FontWeight::SEMIBOLD, tokens.accent)
    } else {
        (tokens.label_dim, FontWeight::MEDIUM, Color::TRANSPARENT)
    };
    let hover = paint(tokens.label_dim);
    let ring = div()
        .absolute()
        .left(px(-RING_GAP))
        .top(px(-RING_GAP))
        .w(px(thumb.width + 2.0 * RING_GAP))
        .h(px(thumb.height + 2.0 * RING_GAP))
        .rounded(px(SPACE_RADIUS + RING_GAP))
        .border_2()
        .border_color(paint(ring))
        .when(!active, |ring| {
            ring.group_hover(group.clone(), move |ring| ring.border_color(hover))
        });
    let label = div()
        .absolute()
        .left_0()
        .top(px(thumb.height))
        .w(px(thumb.width))
        .h(px(SPACES_LABEL))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.0))
        .line_height(px(16.0))
        .font_weight(weight)
        .text_color(paint(ink))
        .child(
            div()
                .truncate()
                .child(SharedString::from(format!("Escritorio {id}"))),
        );
    let handle = handle.clone();
    div()
        .id(("space", id as usize))
        .group(group)
        .debug_selector(move || format!("space-{id}"))
        .absolute()
        .left(px(thumb.x - sheet.x))
        .top(px(thumb.y - sheet.y))
        .w(px(thumb.width))
        .h(px(thumb.height + SPACES_LABEL))
        .cursor_pointer()
        .active(|space| space.opacity(PRESSED))
        .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            handle.update(cx, |shell, cx| shell.switch_workspace(id, cx));
        })
        .child(
            img(wallpaper.clone())
                .absolute()
                .left_0()
                .top_0()
                .w(px(thumb.width))
                .h(px(thumb.height))
                .rounded(px(SPACE_RADIUS)),
        )
        .children(windows)
        .child(ring)
        .child(label)
}

/// Una ventana con su imagen, que ya viene del tamaño de `rect`. `place` es dónde va.
fn window_picture(place: Div, image: Arc<RenderImage>, rect: Rect, tokens: &Tokens) -> Div {
    let radius = px(WINDOW_RADIUS.min(rect.width.min(rect.height) / 2.0));
    place
        .child(
            img(image)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .object_fit(ObjectFit::Fill)
                .rounded(radius),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .rounded(radius)
                .border_1()
                .border_color(paint(window_edge(tokens.appearance))),
        )
}

/// Una ventana de la que no hay imagen: una placa con el icono de su aplicación, si se conoce.
/// `place` es dónde va y `rect`, lo que ocupa.
fn window_card(
    place: Div,
    window: &WindowBox,
    rect: Rect,
    apps: &[AppEntry],
    tokens: &Tokens,
) -> Div {
    let (fill, edge) = window_paint(tokens.appearance);
    let short = rect.width.min(rect.height);
    let side = (short * ICON.0).clamp(ICON.1, ICON.2);
    let picture = launcher::app_of(apps, &window.class)
        .and_then(|app| app.icon_path.clone())
        // En una ventana más pequeña que su icono no cabe.
        .filter(|_| side + 2.0 <= short)
        .map(|path| {
            img(path)
                .flex_none()
                .size(px(side))
                .object_fit(ObjectFit::Contain)
        });
    place
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(WINDOW_RADIUS.min(short / 2.0)))
        .bg(paint(fill))
        .border_1()
        .border_color(paint(edge))
        .children(picture)
}
