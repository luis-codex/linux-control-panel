//! Lo que se mueve en la superficie de los paneles sin que el panel se abra o se cierre: los
//! avisos que asoman, los interruptores y el tirador del volumen.

use std::sync::Arc;

use gpui::{
    AppContext as _, Bounds, Entity, Modifiers, MouseButton, Pixels, TestAppContext,
    VisualTestContext, point, px,
};

use super::bounds;
use crate::domain::detail::Detail;
use crate::domain::layout::{BAR_HEIGHT, Control, NOTICE_GAP};
use crate::domain::memory::MemoryNotifications;
use crate::domain::notifications::Message;
use crate::domain::panels::DWELL;
use crate::domain::settings::Settings;
use crate::domain::sound::Level;
use crate::domain::theme::Appearance;
use crate::domain::wallpaper;
use crate::ui::desktop::{HangingView, Pace};
use crate::ui::shell::{Mode, Panel, Services, Shell, State};

mod hud;

/// La superficie de los paneles con movimiento y los avisos a mano: un fotograma cada centésima,
/// como en una pantalla de 100 Hz.
struct Moving<'a> {
    shell: Entity<Shell>,
    view: Entity<HangingView>,
    feed: Arc<MemoryNotifications>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Moving<'a> {
    fn open(cx: &'a mut TestAppContext) -> Self {
        let wallpaper = Arc::new(wallpaper::generated(96, 54));
        let mut services = Services::demo(wallpaper, Settings::default(), Appearance::Dark);
        let feed = Arc::new(MemoryNotifications::default());
        services.notifications = feed.clone();
        let (state, _) = State::read(&services);
        let shell = cx.new(|cx| Shell::new(services, state, Mode::Desktop, cx));
        let view_shell = shell.clone();
        let (view, cx) = cx.add_window_view(|window, cx| {
            let size = window.viewport_size();
            let stage = (f32::from(size.width), f32::from(size.height) + BAR_HEIGHT);
            let pace = Pace::Fixed(0.01);
            HangingView::new(view_shell, stage, (0.0, BAR_HEIGHT), pace, window, cx)
        });
        Self {
            shell,
            view,
            feed,
            cx,
        }
    }

    /// Como en pantalla: con algo que enseñar llega lo que hay detrás.
    fn show(&mut self) {
        let behind = Arc::new(wallpaper::generated(96, 54));
        self.view.update(self.cx, |view, cx| view.show(behind, cx));
        self.cx.run_until_parked();
    }

    /// Una aplicación manda un aviso y el escritorio lo enseña.
    fn arrive(&mut self, summary: &str) {
        self.feed.post(Message {
            summary: summary.to_string(),
            ..Message::default()
        });
        self.cx.executor().advance_clock(DWELL);
        self.cx.run_until_parked();
        self.show();
    }

    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }

    /// Los avisos que asoman, contando el que aún se esté yendo.
    fn showing(&mut self) -> usize {
        self.view
            .read_with(self.cx, |view, _| view.banners_showing())
    }

    fn at(&mut self, selector: &'static str) -> Bounds<Pixels> {
        bounds(self.cx, selector)
    }
}

/// Un aviso nuevo entra de lado en el sitio que le dejan los que ya asomaban; al quitarlo, se
/// funde y los demás vuelven.
#[gpui::test]
fn a_new_banner_comes_in_from_the_side_once_the_others_made_room(cx: &mut TestAppContext) {
    let mut stage = Moving::open(cx);
    stage.arrive("uno");
    stage.frames(80);
    let rest = stage.at("banner-1");
    assert_eq!(stage.showing(), 1);

    stage.arrive("dos");
    stage.frames(5);
    assert!(
        stage.at("banner-1").top() > rest.top(),
        "el de antes ya le hace sitio"
    );
    assert!(
        stage.at("banner-2").left() > rest.left(),
        "el nuevo viene de lado"
    );
    assert_eq!(stage.at("banner-2").top(), rest.top());
    stage.frames(80);
    assert_eq!(stage.at("banner-2").origin, rest.origin);
    assert_eq!(
        stage.at("banner-1").top(),
        rest.bottom() + px(NOTICE_GAP),
        "el de antes queda debajo"
    );

    stage
        .shell
        .update(stage.cx, |shell, cx| shell.dismiss_notice(2, cx));
    stage.cx.run_until_parked();
    stage.frames(2);
    assert_eq!(
        stage.showing(),
        2,
        "el que se va se sigue viendo un momento"
    );
    stage.frames(80);
    assert_eq!(stage.showing(), 1);
    assert_eq!(stage.at("banner-1").origin, rest.origin);
}

/// Al abrirse el centro, el aviso que asomaba se funde encima de su renglón de arriba. Mientras
/// se va ya no se toca: el clic es para el botón que tiene debajo.
#[gpui::test]
fn a_banner_on_its_way_out_leaves_the_clicks_to_what_is_under_it(cx: &mut TestAppContext) {
    let mut stage = Moving::open(cx);
    stage.arrive("uno");
    stage.frames(80);
    stage.shell.update(stage.cx, |shell, cx| {
        shell.toggle_panel(Panel::Notifications, cx)
    });
    stage.show();
    stage.frames(3);
    assert_eq!(stage.showing(), 1, "el aviso aún se está yendo");
    let clear = stage.at("center-clear");
    assert!(
        clear.intersects(&stage.at("banner-1")),
        "y está encima del botón que vacía el centro"
    );
    stage.cx.simulate_click(clear.center(), Modifiers::none());
    stage.cx.run_until_parked();
    stage.shell.read_with(stage.cx, |shell, _| {
        assert!(
            shell.center().notices().is_empty(),
            "el clic llegó al botón"
        );
        assert!(shell.is_open(Panel::Notifications));
    });
}

/// Un interruptor no salta: su tirador recorre el carril.
#[gpui::test]
fn a_flipped_switch_slides_along_its_track(cx: &mut TestAppContext) {
    let mut stage = Moving::open(cx);
    stage.shell.update(stage.cx, |shell, cx| {
        shell.toggle_panel(Panel::ControlCenter, cx);
        shell.show_detail(Some(Detail::Wifi), cx);
    });
    stage.show();
    stage.frames(120);
    let on = stage.at("switch-knob");

    stage
        .shell
        .update(stage.cx, |shell, cx| shell.flip(Control::Wifi, cx));
    stage.cx.run_until_parked();
    stage.frames(5);
    let midway = stage.at("switch-knob");
    assert!(midway.left() < on.left(), "ya va de camino");
    stage.frames(80);
    let off = stage.at("switch-knob");
    assert!(
        off.left() < midway.left(),
        "a medio camino aún no había llegado"
    );
    assert_eq!(on.left() - off.left(), px(16.0), "recorre el carril entero");
}

/// El tirador del volumen va a su sitio cuando el volumen cambia solo; arrastrado, no hay muelle
/// que valga: está donde el puntero.
#[gpui::test]
fn the_volume_knob_glides_to_a_new_level_but_follows_a_drag_exactly(cx: &mut TestAppContext) {
    let mut stage = Moving::open(cx);
    stage.shell.update(stage.cx, |shell, cx| {
        shell.toggle_panel(Panel::ControlCenter, cx)
    });
    stage.show();
    stage.frames(120);
    let before = stage.at("sound-knob");

    stage
        .shell
        .update(stage.cx, |shell, cx| shell.set_volume(Level::new(0.9), cx));
    stage.cx.run_until_parked();
    stage.frames(4);
    let midway = stage.at("sound-knob");
    assert!(midway.left() > before.left(), "ya va de camino");
    stage.frames(80);
    let after = stage.at("sound-knob");
    assert!(
        after.left() > midway.left(),
        "a medio camino aún no había llegado"
    );

    let track = stage.at("sound-track");
    let grab = after.center();
    let quarter = point(track.left() + track.size.width * 0.25, grab.y);
    let none = Modifiers::none();
    stage.cx.simulate_mouse_down(grab, MouseButton::Left, none);
    for x in [grab.x - px(8.0), quarter.x + px(30.0), quarter.x] {
        let at = point(x, grab.y);
        stage
            .cx
            .simulate_mouse_move(at, Some(MouseButton::Left), none);
    }
    stage.cx.run_until_parked();
    stage.frames(1);
    let dragged = stage.at("sound-knob");
    assert!(
        (dragged.center().x - quarter.x).abs() < px(1.5),
        "el tirador está en {:?} y el puntero en {:?}",
        dragged.center().x,
        quarter.x
    );
    stage.cx.simulate_mouse_up(quarter, MouseButton::Left, none);
}
