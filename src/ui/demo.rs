//! La ventana de demostración: fondo, barra y todos los paneles a la vez, sobre servicios en
//! memoria. Sirve para ver los temas y para las capturas; no toca el sistema.

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, KeyBinding, Subscription, Window, actions, div,
    img, prelude::*,
};

use crate::domain::layout;
use crate::domain::theme::{self, Appearance, BarStyle, ThemeKind};
use crate::ui::shared::scene::Scene;
use crate::ui::shell::Shell;
use crate::ui::{FONT, menu_bar, panels};

actions!(
    demo,
    [
        UseLiquidGlass,
        UseVibrancy,
        UseLight,
        UseDark,
        UseTransparentBar,
        UseBarBackground,
        ToggleMonitor,
        Quit
    ]
);

const KEY_CONTEXT: &str = "Demo";

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("1", UseLiquidGlass, Some(KEY_CONTEXT)),
        KeyBinding::new("2", UseVibrancy, Some(KEY_CONTEXT)),
        KeyBinding::new("c", UseLight, Some(KEY_CONTEXT)),
        KeyBinding::new("o", UseDark, Some(KEY_CONTEXT)),
        KeyBinding::new("t", UseTransparentBar, Some(KEY_CONTEXT)),
        KeyBinding::new("f", UseBarBackground, Some(KEY_CONTEXT)),
        KeyBinding::new("m", ToggleMonitor, Some(KEY_CONTEXT)),
        KeyBinding::new("escape", Quit, Some(KEY_CONTEXT)),
        KeyBinding::new("q", Quit, Some(KEY_CONTEXT)),
    ]);
}

pub struct DemoView {
    shell: Entity<Shell>,
    scene: Option<Scene>,
    focus_handle: FocusHandle,
    _observe: Subscription,
}

impl DemoView {
    pub fn new(shell: Entity<Shell>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        let observe = cx.observe(&shell, |_, _, cx| cx.notify());
        Self {
            shell,
            scene: None,
            focus_handle,
            _observe: observe,
        }
    }

    fn set_theme(&mut self, theme: ThemeKind, cx: &mut Context<Self>) {
        self.shell
            .update(cx, |shell, cx| shell.set_theme(theme, cx));
    }

    fn set_appearance(&mut self, appearance: Appearance, cx: &mut Context<Self>) {
        self.shell
            .update(cx, |shell, cx| shell.set_appearance(appearance, cx));
    }

    fn set_menu_bar(&mut self, style: BarStyle, cx: &mut Context<Self>) {
        self.shell
            .update(cx, |shell, cx| shell.set_menu_bar(style, cx));
    }
}

impl Focusable for DemoView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for DemoView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        let (width, height) = (f32::from(size.width), f32::from(size.height));
        let root = div()
            .id("demo")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|view, _: &UseLiquidGlass, _, cx| {
                view.set_theme(ThemeKind::LiquidGlass, cx)
            }))
            .on_action(
                cx.listener(|view, _: &UseVibrancy, _, cx| view.set_theme(ThemeKind::Vibrancy, cx)),
            )
            .on_action(
                cx.listener(|view, _: &UseLight, _, cx| view.set_appearance(Appearance::Light, cx)),
            )
            .on_action(
                cx.listener(|view, _: &UseDark, _, cx| view.set_appearance(Appearance::Dark, cx)),
            )
            .on_action(cx.listener(|view, _: &UseTransparentBar, _, cx| {
                view.set_menu_bar(BarStyle::Transparent, cx)
            }))
            .on_action(cx.listener(|view, _: &UseBarBackground, _, cx| {
                view.set_menu_bar(BarStyle::WithBackground, cx)
            }))
            .on_action(cx.listener(|view, _: &ToggleMonitor, _, cx| {
                view.shell.update(cx, |shell, cx| {
                    shell.set_system_monitor(!shell.shows_monitor(), cx);
                });
            }))
            .on_action(|_: &Quit, _, cx| cx.quit())
            .relative()
            .size_full()
            .overflow_hidden()
            .font_family(FONT);
        // Antes del primer `configure` la ventana aún no tiene tamaño.
        if width < 1.0 || height < 1.0 {
            return root;
        }
        let shell = self.shell.read(cx);
        let state = shell.state();
        let tokens = theme::tokens(state.settings.theme, state.appearance);
        let layout = layout::layout(width, height).staged();
        let scale = window.scale_factor();
        let scene = Scene::ensure(
            &mut self.scene,
            &state.wallpaper,
            (width, height),
            scale,
            window,
        );
        scene.sweep_windows(shell.previews(), window);
        let background = scene.background();
        let glass = scene.bar(&tokens, state.settings.menu_bar, &layout);
        // La tinta de la barra puede no ser la del modo: ver `Bar::ink`.
        let ink = theme::tokens(tokens.kind, glass.ink);
        let pieces = panels::render(shell, &self.shell, &tokens, &layout, scene, 0.0);
        root.child(img(background).absolute().top_0().left_0().size_full())
            .child(menu_bar::render(
                shell,
                &self.shell,
                &ink,
                &layout,
                &glass,
                menu_bar::marker_target(&state.workspaces),
            ))
            .children(pieces)
    }
}
