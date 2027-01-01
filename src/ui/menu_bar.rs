//! La barra de menús: de lado a lado en lo alto de la pantalla, como en macOS.
//!
//! A la izquierda van el menú del sistema y la aplicación en primer plano, y en el centro, los
//! espacios de trabajo. No lleva los menús de la aplicación (Archivo, Edición…): en Hyprland las
//! aplicaciones no los publican.

use gpui::{
    App, ClickEvent, Context, Div, Entity, FontWeight, MouseButton, MouseDownEvent, SharedString,
    Stateful, Subscription, Window, div, img, prelude::*, px,
};

use crate::domain::detail::Detail;
use crate::domain::layout::{self, BAR_PAD, Layout};
use crate::domain::radio::Radio;
use crate::domain::sound::Loudness;
use crate::domain::theme::{self, Tokens};
use crate::ui::FONT;
use crate::ui::shared::assets::Icon;
use crate::ui::shared::pointer;
use crate::ui::shared::scene::{Bar, Scene};
use crate::ui::shared::widgets::{PRESSED, icon, logo, paint};
use crate::ui::shell::{Panel, Shell};

mod recording;
mod spaces;
mod vitals;
mod voice;

pub use spaces::marker_target;

/// Ancho y alto de un icono de la barra con su resalte, y hueco entre un elemento y el siguiente.
const ITEM: (f32, f32) = (30.0, 22.0);
const GAP: f32 = 2.0;
/// Lado de los iconos y del logotipo del sistema.
const GLYPH: f32 = 16.0;
/// Lado de la luna de «no molestar», junto a la hora.
const QUIET: f32 = 13.0;

/// La barra dentro de su propia superficie, pegada a lo alto de la pantalla.
pub struct BarView {
    shell: Entity<Shell>,
    /// Tamaño de la pantalla en px lógicos: el cristal se calcula contra el fondo entero.
    stage: (f32, f32),
    scene: Option<Scene>,
    _observe: Subscription,
}

impl BarView {
    pub fn new(shell: Entity<Shell>, stage: (f32, f32), cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&shell, |_, _, cx| cx.notify());
        Self {
            shell,
            stage,
            scene: None,
            _observe: observe,
        }
    }
}

impl BarView {
    /// Le dice al escritorio a cuántos px pinta esta pantalla las ventanas en la vista de los
    /// espacios: de ese tamaño se piden sus imágenes. La densidad de la pantalla solo se sabe
    /// aquí, con la superficie ya puesta, y puede cambiar: se mira en cada fotograma.
    fn tell_screen(&self, layout: &Layout, scale: f32, cx: &mut Context<Self>) {
        let painted = layout.window_density(scale);
        if self.shell.read(cx).windows_painted_at() == painted {
            return;
        }
        let shell = self.shell.clone();
        // A medio pintar no se cambia el escritorio: al acabar este fotograma.
        cx.defer(move |cx| shell.update(cx, |shell, cx| shell.paint_windows_at(painted, cx)));
    }
}

impl Render for BarView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let layout = layout::layout(self.stage.0, self.stage.1);
        let scale = window.scale_factor();
        self.tell_screen(&layout, scale, cx);
        let shell = self.shell.read(cx);
        let state = shell.state();
        let tokens = theme::tokens(state.settings.theme, state.appearance);
        let scene = Scene::ensure(&mut self.scene, &state.wallpaper, self.stage, scale, window);
        let glass = scene.bar(&tokens, state.settings.menu_bar, &layout);
        // La tinta de la barra puede no ser la del modo: ver `Bar::ink`.
        let ink = theme::tokens(tokens.kind, glass.ink);
        let marker = marker_target(&state.workspaces);
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .font_family(FONT)
            .child(pointer::on_leave(|_, _| ()))
            .child(render(shell, &self.shell, &ink, &layout, &glass, marker))
    }
}

/// `tokens` son los de la tinta de la barra, que puede no ser la del modo: ver `Bar::ink`.
/// `marker` es dónde va el resalte del espacio en pantalla: ver [`marker_target`].
pub fn render(
    shell: &Shell,
    handle: &Entity<Shell>,
    tokens: &Tokens,
    layout: &Layout,
    glass: &Bar,
    marker: Option<f32>,
) -> Div {
    let state = shell.state();
    let (bar, capsule) = (layout.bar, layout.capsule);
    let text = |label: SharedString, weight: FontWeight| {
        div()
            .flex_none()
            .px(px(8.0))
            .text_size(px(13.0))
            .line_height(px(16.0))
            .font_weight(weight)
            .text_color(paint(tokens.label))
            .child(label)
    };
    let opens = |panel: Panel| {
        let handle = handle.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            handle.update(cx, |shell, cx| shell.press(panel, cx));
        }
    };
    // Con solo dejar el puntero encima también se abre: no hace falta el clic.
    let aims = |source: &'static str, panel: Panel| {
        let handle = handle.clone();
        move |over: &bool, _: &mut Window, cx: &mut App| {
            handle.update(cx, |shell, cx| shell.aim(source, panel, *over, cx));
        }
    };
    let item = |id: &'static str, glyph: Icon, panel: Panel, lit: bool| {
        status(tokens, id, lit)
            .child(icon(glyph, GLYPH, tokens.label))
            .on_click(opens(panel))
            .when(panel.opens_on_hover(), |item| {
                item.on_hover(aims(id, panel))
            })
    };
    // Los iconos de los controles abren el panel de control con su detalle ya a la vista, y el
    // del panel, con todos los controles.
    let control = |id: &'static str, glyph: Icon, target: Option<Detail>| {
        let lit = shell.is_open(Panel::ControlCenter) && shell.detail() == target;
        let (pressed, hovered) = (handle.clone(), handle.clone());
        status(tokens, id, lit)
            .child(icon(glyph, GLYPH, tokens.label))
            .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                pressed.update(cx, |shell, cx| shell.press_control(target, cx));
            })
            .on_hover(move |over: &bool, _: &mut Window, cx: &mut App| {
                hovered.update(cx, |shell, cx| shell.aim_control(id, target, *over, cx));
            })
    };
    let system = status(tokens, "bar-system", shell.is_open(Panel::SystemMenu))
        .child(logo(&state.system, GLYPH, tokens.label))
        .on_click(opens(Panel::SystemMenu))
        .on_hover(aims("bar-system", Panel::SystemMenu));
    let app = state
        .active_app()
        .map(|name| text(name.into(), FontWeight::BOLD));
    let sound = match state.sound.loudness() {
        Loudness::Silent => Icon::VolumeOff,
        Loudness::Quiet => Icon::VolumeLow,
        Loudness::Loud => Icon::Volume,
    };
    let radio = |radio: &Radio, id: &'static str, on: Icon, off: Icon, detail: Detail| {
        radio.is_available().then(|| {
            let glyph = if radio.is_on() { on } else { off };
            control(id, glyph, Some(detail))
        })
    };
    // Mientras se graba la pantalla la barra lo dice: cuánto lleva y, con un clic, parar.
    let recording = shell
        .recording_time()
        .map(|time| recording::indicator(handle, tokens, time));
    let group = || div().flex().items_center().gap(px(GAP));
    // Lo que aparece de vez en cuando va a la izquierda: al salir no mueve lo demás.
    let right = group()
        .children(voice::indicator(shell, handle, tokens))
        .children(recording)
        .children(vitals::indicator(shell, handle, tokens))
        .child(control("bar-sound", sound, Some(Detail::Sound)))
        .children(radio(
            &state.bluetooth,
            "bar-bluetooth",
            Icon::Bluetooth,
            Icon::BluetoothOff,
            Detail::Bluetooth,
        ))
        .children(radio(
            &state.wifi,
            "bar-wifi",
            Icon::Wifi,
            Icon::WifiOff,
            Detail::Wifi,
        ))
        .child(item(
            "bar-search",
            Icon::Search,
            Panel::Spotlight,
            shell.is_open(Panel::Spotlight),
        ))
        .child(control("bar-control-center", Icon::Settings2, None))
        .child(
            clock(shell, tokens)
                .on_click(opens(Panel::Notifications))
                .on_hover(aims("bar-clock", Panel::Notifications)),
        );
    // Los espacios van en el centro de la cápsula, sin contar lo que ocupen los lados.
    let centre = spaces::indicator(shell, handle, tokens, marker).map(|spaces| {
        div()
            .absolute()
            .left_0()
            .top_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(spaces)
    });
    let closes = {
        let handle = handle.clone();
        move |_: &MouseDownEvent, _: &mut Window, cx: &mut App| {
            handle.update(cx, |shell, cx| shell.close_panels(cx));
        }
    };
    div()
        .absolute()
        .left(px(bar.x))
        .top(px(bar.y))
        .w(px(bar.width))
        .h(px(bar.height))
        .occlude()
        // Pulsar en la barra, fuera de sus elementos, cierra lo que esté abierto.
        .on_mouse_down(MouseButton::Left, closes)
        .children(glass.image.clone().map(|image| {
            img(image)
                .absolute()
                .left(px(glass.place.x - bar.x))
                .top(px(glass.place.y - bar.y))
                .w(px(glass.place.width))
                .h(px(glass.place.height))
        }))
        .child(
            // Los elementos van dentro de la cápsula, lleve fondo o no: al cambiar de fondo no se
            // mueven.
            div()
                .absolute()
                .left(px(capsule.x - bar.x))
                .top(px(capsule.y - bar.y))
                .w(px(capsule.width))
                .h(px(capsule.height))
                .flex()
                .items_center()
                .justify_between()
                .px(px(BAR_PAD))
                .child(group().child(system).children(app))
                .child(right)
                .children(centre),
        )
}

/// La fecha y la hora: de ellas cuelga el centro de notificaciones. Con «no molestar» puesto
/// llevan delante una luna.
fn clock(shell: &Shell, tokens: &Tokens) -> Stateful<Div> {
    let highlight = paint(tokens.selection);
    let quiet = shell
        .center()
        .is_quiet()
        .then(|| icon(Icon::Moon, QUIET, tokens.label).debug_selector(|| "bar-quiet".to_string()));
    div()
        .id("bar-clock")
        .debug_selector(|| "bar-clock".to_string())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.0))
        .h(px(ITEM.1))
        .px(px(8.0))
        .rounded_full()
        .cursor_pointer()
        // Como los demás elementos: que la pulsación no llegue a la barra.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .when(shell.is_open(Panel::Notifications), |item| {
            item.bg(highlight)
        })
        .hover(|item| item.bg(highlight))
        .active(|item| item.opacity(PRESSED))
        .children(quiet)
        .child(
            div()
                .text_size(px(13.0))
                .line_height(px(16.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(paint(tokens.label))
                .child(shell.clock()),
        )
}

/// Un elemento de la barra, aún sin su icono. `lit` lo resalta, como el del panel de control
/// mientras está abierto.
fn status(tokens: &Tokens, id: &'static str, lit: bool) -> Stateful<Div> {
    let highlight = paint(tokens.selection);
    div()
        .id(id)
        .debug_selector(|| id.to_string())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(px(ITEM.0))
        .h(px(ITEM.1))
        .rounded_full()
        .cursor_pointer()
        // Lo que hace un elemento lo hace su clic: que la pulsación no llegue a la barra, que
        // cerraría el panel justo antes de que el clic lo volviera a abrir.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .when(lit, |item| item.bg(highlight))
        .hover(|item| item.bg(highlight))
        .active(|item| item.opacity(PRESSED))
}
