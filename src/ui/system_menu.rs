//! El menú del sistema: cuelga del logotipo de la barra. Dice qué sistema es y qué versión de
//! este programa corre, deja elegir el tema, el fondo de la barra y si lleva el monitor del
//! equipo, que se guardan al cambiarlos, y reinicia o apaga el equipo. El modo claro u oscuro no va aquí: está en el panel
//! de control.

use std::sync::Arc;

use gpui::{
    AnyElement, App, ClickEvent, Div, Entity, FontWeight, RenderImage, SharedString, Stateful,
    Window, div, prelude::*, px,
};

use crate::domain::layout::{MENU_PAD, MENU_RADIUS, MenuLine, Rect};
use crate::domain::power::PowerAction;
use crate::domain::system::System;
use crate::domain::theme::{BarStyle, ThemeKind, Tokens};
use crate::ui::shared::assets::Icon;
use crate::ui::shared::widgets::{PRESSED, caption, glass, icon, logo, paint, title};
use crate::ui::shell::{Mode, Shell};

/// Nombre y versión de este programa, como los enseña el menú.
pub const APP_NAME: &str = "Linux Control Panel";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Aire de un renglón a cada lado, lado de la marca de lo elegido y del logotipo de la cabecera.
const INSET: f32 = 8.0;
const CHECK: f32 = 14.0;
const LOGO: f32 = 28.0;

/// Lo que hace un renglón al elegirlo.
#[derive(Clone, Copy)]
enum Pick {
    Theme(ThemeKind),
    Bar(BarStyle),
    /// Poner o quitar el monitor del equipo de la barra.
    Monitor(bool),
    Power(PowerAction),
    Quit,
}

/// Un renglón del menú.
enum Entry {
    Header,
    Separator,
    Heading(SharedString),
    Choice {
        /// Nombre para los tests: `menu-NOMBRE`.
        name: &'static str,
        label: SharedString,
        checked: bool,
        /// Espera una segunda pulsación para hacerlo: se resalta.
        armed: bool,
        /// La tecla que hace lo mismo; solo las hay en la demostración.
        key: Option<&'static str>,
        pick: Pick,
    },
    /// Algo que salió mal; por ejemplo, que la elección no se pudo guardar.
    Notice(SharedString),
}

impl Entry {
    fn line(&self) -> MenuLine {
        match self {
            Self::Header => MenuLine::Header,
            Self::Separator => MenuLine::Separator,
            Self::Heading(_) => MenuLine::Heading,
            Self::Choice { .. } => MenuLine::Choice,
            Self::Notice(_) => MenuLine::Notice,
        }
    }
}

/// Los renglones del menú, de arriba abajo.
fn entries(shell: &Shell) -> Vec<Entry> {
    let settings = shell.state().settings;
    let demo = shell.mode() == Mode::Demo;
    let key = |key: &'static str| demo.then_some(key);
    let mut entries = vec![
        Entry::Header,
        Entry::Separator,
        Entry::Heading("Tema".into()),
    ];
    for (theme, shortcut) in ThemeKind::ALL.into_iter().zip(["1", "2"]) {
        entries.push(Entry::Choice {
            name: theme.slug(),
            label: theme.label().into(),
            checked: settings.theme == theme,
            armed: false,
            key: key(shortcut),
            pick: Pick::Theme(theme),
        });
    }
    entries.extend([Entry::Separator, Entry::Heading("Barra de menús".into())]);
    for (style, shortcut) in BarStyle::ALL.into_iter().zip(["T", "F"]) {
        entries.push(Entry::Choice {
            name: style.slug(),
            label: style.label().into(),
            checked: settings.menu_bar == style,
            armed: false,
            key: key(shortcut),
            pick: Pick::Bar(style),
        });
    }
    // Lo que la barra lleva o no lleva: una marca dice que sí.
    let monitor = shell.shows_monitor();
    entries.extend([
        Entry::Separator,
        Entry::Choice {
            name: "monitor",
            label: "Monitor del sistema".into(),
            checked: monitor,
            armed: false,
            key: key("M"),
            pick: Pick::Monitor(!monitor),
        },
        Entry::Separator,
    ]);
    for action in PowerAction::ALL {
        let armed = shell.armed() == Some(action);
        let label = if armed {
            action.confirmation()
        } else {
            action.label()
        };
        entries.push(Entry::Choice {
            name: action.slug(),
            label: label.into(),
            checked: false,
            armed,
            key: None,
            pick: Pick::Power(action),
        });
    }
    entries.extend([
        Entry::Separator,
        Entry::Heading(format!("{APP_NAME} · versión {VERSION}").into()),
    ]);
    entries.extend(shell.notice().map(Entry::Notice));
    // En la demostración no hay barra que cerrar.
    if !demo {
        entries.push(Entry::Choice {
            name: "quit",
            label: format!("Salir de {APP_NAME}").into(),
            checked: false,
            armed: false,
            key: None,
            pick: Pick::Quit,
        });
    }
    entries
}

/// Qué renglones lleva el menú ahora: de ellos sale su alto.
pub fn lines(shell: &Shell) -> Vec<MenuLine> {
    entries(shell).iter().map(Entry::line).collect()
}

pub fn render(
    shell: &Shell,
    handle: &Entity<Shell>,
    tokens: &Tokens,
    rect: Rect,
    image: Arc<RenderImage>,
) -> Stateful<Div> {
    let rows = entries(shell)
        .into_iter()
        .enumerate()
        .map(|(index, entry)| row(index, entry, shell, handle, tokens));
    glass(rect, MENU_RADIUS, image, tokens.shadow)
        .id("system-menu")
        .debug_selector(|| "system-menu".to_string())
        .occlude()
        .child(
            div()
                .size_full()
                .flex()
                .flex_col()
                .p(px(MENU_PAD))
                .children(rows),
        )
}

fn row(
    index: usize,
    entry: Entry,
    shell: &Shell,
    handle: &Entity<Shell>,
    tokens: &Tokens,
) -> AnyElement {
    let height = px(entry.line().height());
    let line = || div().flex_none().h(height).px(px(INSET));
    match entry {
        Entry::Header => header(&shell.state().system, tokens)
            .h(height)
            .into_any_element(),
        Entry::Separator => line()
            .flex()
            .items_center()
            .child(div().w_full().h(px(1.0)).bg(paint(tokens.separator)))
            .into_any_element(),
        Entry::Heading(text) => line()
            .flex()
            .items_center()
            .child(caption(text, tokens.label_dim).font_weight(FontWeight::SEMIBOLD))
            .into_any_element(),
        Entry::Notice(text) => line()
            .debug_selector(|| "menu-notice".to_string())
            .text_size(px(11.0))
            .line_height(px(14.0))
            .text_color(paint(tokens.label))
            .line_clamp(2)
            .child(text)
            .into_any_element(),
        Entry::Choice {
            name,
            label,
            checked,
            armed,
            key,
            pick,
        } => {
            let handle = handle.clone();
            let hover = paint(tokens.selection);
            let mark = checked.then(|| icon(Icon::Check, CHECK, tokens.label));
            let shortcut = key.map(|key| {
                div()
                    .flex_none()
                    .text_color(paint(tokens.label_dim))
                    .child(key)
            });
            line()
                .id(("menu-choice", index))
                .debug_selector(move || format!("menu-{name}"))
                .flex()
                .items_center()
                .gap(px(6.0))
                // Concéntrico con el menú.
                .rounded(px(MENU_RADIUS - MENU_PAD))
                .cursor_pointer()
                .hover(move |row| row.bg(hover))
                .active(|row| row.opacity(PRESSED))
                .when(armed, |row| row.bg(hover).font_weight(FontWeight::SEMIBOLD))
                .text_size(px(13.0))
                .line_height(px(16.0))
                .text_color(paint(tokens.label))
                .child(div().flex_none().w(px(CHECK)).children(mark))
                .child(div().flex_1().min_w_0().truncate().child(label))
                .children(shortcut)
                .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    handle.update(cx, |shell, cx| match pick {
                        Pick::Theme(theme) => shell.set_theme(theme, cx),
                        Pick::Bar(style) => shell.set_menu_bar(style, cx),
                        Pick::Monitor(on) => shell.set_system_monitor(on, cx),
                        Pick::Power(action) => shell.power(action, cx),
                        Pick::Quit => shell.quit(cx),
                    });
                })
                .into_any_element()
        }
    }
}

/// Quién es el sistema: su logotipo, su nombre y la versión del núcleo.
fn header(system: &System, tokens: &Tokens) -> Div {
    let kernel = system
        .kernel
        .as_ref()
        .map(|kernel| caption(format!("Núcleo {kernel}"), tokens.label_dim));
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.0))
        .px(px(INSET))
        .debug_selector(|| "menu-header".to_string())
        .child(logo(system, LOGO, tokens.label))
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(title(system.name.clone(), tokens.label))
                .children(kernel),
        )
}
