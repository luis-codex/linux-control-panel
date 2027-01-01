//! Un grupo de avisos de la misma aplicación: plegado, los que no se ven asoman por debajo del
//! primero; desplegado, lo encabeza un renglón que dice de quién son y deja plegarlo o quitarlos.

use gpui::{AnyElement, App, ClickEvent, Context, SharedString, Window, div, prelude::*, px};

use super::{LIFT, Spot, chip, face, under};
use crate::domain::layout::{NOTICE_RADIUS, PILE_INSET, PILE_STEP, PILES, Rect};
use crate::domain::theme;
use crate::ui::panels::Frame;
use crate::ui::shared::assets::Icon;
use crate::ui::shared::scene::Scene;
use crate::ui::shared::widgets::{PRESSED, glass, icon, title};
use crate::ui::shell::Shell;

/// Alto de los botones de la cabecera, ancho del que pliega el grupo y hueco entre los dos.
const BUTTON: f32 = 24.0;
const FOLD: f32 = 108.0;
const BETWEEN: f32 = 6.0;
/// Lado del aspa del botón que quita el grupo.
const CROSS: f32 = 10.0;
/// Alto de la pieza con la que asoma cada aviso de detrás: basta con que lleve las esquinas.
const EDGE: f32 = 2.0 * NOTICE_RADIUS;
/// Cuánto se ve cada uno: el de más atrás, menos.
const DEPTH: [f32; PILES] = [0.8, 0.55];
/// Lo que se dice de quién avisa cuando no lo dice él.
const SOMEONE: &str = "Avisos";
/// Ancho, más o menos, de una letra del nombre y lo que se le añade: de ahí sale lo que se
/// desenfoca detrás de él.
const LETTER: f32 = 7.5;
const LETTERS_PAD: f32 = 12.0;

/// La cabecera de un grupo desplegado: de quién son los avisos, suelto, y dos botones de
/// cristal, el que vuelve a plegarlo y el que los quita todos.
pub(super) fn head(frame: &Frame, scene: &mut Scene, app: &str, spot: Spot) -> AnyElement {
    let Frame { handle, tokens, .. } = *frame;
    let Spot {
        rect,
        place,
        live,
        opacity,
    } = spot;
    let top = (rect.height - BUTTON) / 2.0;
    let clear = Rect {
        x: rect.width - BUTTON,
        y: top,
        width: BUTTON,
        height: BUTTON,
    };
    let fold = Rect {
        x: clear.x - BETWEEN - FOLD,
        width: FOLD,
        ..clear
    };
    // De dónde sale el cristal de cada botón: su sitio en la pantalla.
    let seated = |button: Rect| Rect {
        x: place.x + button.x,
        y: place.y + button.y,
        ..button
    };
    let name = match app {
        "" => SOMEONE.to_string(),
        app => app.to_string(),
    };
    let room = (fold.x - BETWEEN).max(0.0);
    let named = Rect {
        width: (name.chars().count() as f32 * LETTER + LETTERS_PAD).min(room),
        ..place
    };
    let (ink, behind) = scene.loose(tokens, named);
    let palette = theme::tokens(tokens.kind, ink);
    let does = |act: fn(&mut Shell, &str, &mut Context<Shell>)| {
        let (handle, app) = (handle.clone(), app.to_string());
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            handle.update(cx, |shell, cx| act(shell, &app, cx));
        }
    };
    let (folds, clears) = (format!("group-fold-{app}"), format!("group-clear-{app}"));
    let whole = format!("group-{app}");
    div()
        .absolute()
        .left(px(rect.x))
        .top(px(rect.y))
        .w(px(rect.width))
        .h(px(rect.height))
        .opacity(opacity)
        .debug_selector(move || whole)
        .children(under(behind, (place.x, place.y)))
        .child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .w(px(room))
                .h_full()
                .flex()
                .items_center()
                .child(title(name, palette.label)),
        )
        .child(
            chip(scene, tokens, fold, seated(fold))
                .id("fold")
                .debug_selector(move || folds)
                .child(face(tokens).child("Mostrar menos"))
                .when(live, |button| {
                    button
                        .cursor_pointer()
                        .occlude()
                        .active(|button| button.opacity(PRESSED))
                        .on_click(does(|shell, app, cx| shell.unfold_group(app, false, cx)))
                }),
        )
        .child(
            chip(scene, tokens, clear, seated(clear))
                .id("clear")
                .debug_selector(move || clears)
                .child(face(tokens).child(icon(Icon::X, CROSS, tokens.label)))
                .when(live, |button| {
                    button
                        .cursor_pointer()
                        .occlude()
                        .active(|button| button.opacity(PRESSED))
                        .on_click(does(|shell, app, cx| shell.clear_group(app, cx)))
                }),
        )
        .into_any_element()
}

/// Lo que asoma de un grupo plegado por debajo del aviso que se ve: el borde de uno o dos más,
/// cada uno más estrecho y más apagado que el anterior. `spot` es el renglón que ocupan, que
/// empieza un hueco por debajo de ese aviso; `bottom`, hasta dónde llega la lista en pantalla.
pub(super) fn pile(
    frame: &Frame,
    scene: &mut Scene,
    app: &str,
    behind: usize,
    spot: Spot,
    bottom: f32,
) -> AnyElement {
    let Frame { handle, tokens, .. } = *frame;
    let Spot {
        rect,
        place,
        live,
        opacity,
    } = spot;
    let edges = behind.min(PILES);
    // El borde de abajo del aviso que se ve: de ahí cuelgan.
    let gap = crate::domain::layout::NOTICE_GAP;
    let (hung, seat) = (rect.y - gap, place.y - gap);
    let name = SharedString::from(format!("pile-{app}"));
    let mut strip = div()
        .id(name.clone())
        .debug_selector(move || name.to_string())
        .absolute()
        .left(px(rect.x))
        .top(px(hung - EDGE))
        .w(px(rect.width))
        .h(px(EDGE + PILE_STEP * edges as f32))
        .opacity(opacity);
    // Primero el de más atrás: los de delante lo tapan.
    for level in (1..=edges).rev() {
        let depth = level as f32;
        let edge = Rect {
            x: PILE_INSET * depth,
            y: PILE_STEP * depth,
            width: (rect.width - 2.0 * PILE_INSET * depth).max(0.0),
            height: EDGE,
        };
        let seated = Rect {
            x: place.x + edge.x,
            y: (seat + edge.y - EDGE).min(bottom - EDGE),
            ..edge
        };
        let image = scene.sheet(tokens, seated, NOTICE_RADIUS);
        strip = strip.child(glass(edge, NOTICE_RADIUS, image, LIFT).opacity(DEPTH[level - 1]));
    }
    if live {
        let (handle, app) = (handle.clone(), app.to_string());
        strip =
            strip
                .cursor_pointer()
                .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    handle.update(cx, |shell, cx| shell.unfold_group(&app, true, cx));
                });
    }
    strip.into_any_element()
}
