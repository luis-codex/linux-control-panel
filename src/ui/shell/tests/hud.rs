//! El volumen que asoma cuando cambia sin que nadie mueva su deslizador.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::*;
use crate::domain::detail::Detail;
use crate::domain::sound::{GLANCE, Level, Nudge, SETTLING};

const A_MOMENT: Duration = Duration::from_millis(100);

fn wait(cx: &mut TestAppContext, time: Duration) {
    cx.executor().advance_clock(time);
    cx.run_until_parked();
}

/// Lo que el sistema tarda en contarle un cambio al escritorio, con margen.
fn settle(cx: &mut TestAppContext) {
    cx.run_until_parked();
    wait(cx, SETTLE);
}

/// Las teclas del volumen, u otro programa, lo dejan en `percent`, y el escritorio se entera.
fn keys(cx: &mut TestAppContext, sound: &MemorySound, percent: u8) {
    sound
        .set_level(Level::new(f32::from(percent) / 100.0))
        .expect("cambiar el volumen");
    settle(cx);
}

/// El escritorio con el sonido ya montado: pasado el arranque, en el que sus cambios no asoman.
fn awake(cx: &mut TestAppContext, services: Services) -> Entity<Shell> {
    let shell = start(cx, services, Mode::Desktop);
    wait(cx, SETTLING);
    shell
}

fn peeking(cx: &mut TestAppContext, shell: &Entity<Shell>) -> bool {
    shell.read_with(cx, |shell, _| shell.hud_shown())
}

/// Un toque a una tecla del volumen, pedido con una orden.
fn press(cx: &mut TestAppContext, shell: &Entity<Shell>, nudge: Nudge) {
    shell.update(cx, |shell, cx| shell.nudge_volume(nudge, cx));
    cx.run_until_parked();
}

/// Con las teclas del teclado el volumen cambia por fuera: asoma un momento y se va solo. A quien
/// pinta se le avisa las dos veces.
#[gpui::test]
fn a_change_from_outside_peeks_for_a_moment_and_leaves_on_its_own(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = awake(cx, rig.services());
    let heard = Arc::new(Mutex::new(0));
    let counter = heard.clone();
    let _subscription = cx.update(|cx| {
        cx.subscribe(&shell, move |_, event: &ShellEvent, _| {
            if matches!(event, ShellEvent::PeeksChanged) {
                *counter.lock().expect("contador") += 1;
            }
        })
    });
    let count = || *heard.lock().expect("contador");
    assert!(!peeking(cx, &shell), "con el volumen quieto no asoma nada");

    keys(cx, &rig.sound, 50);
    assert!(peeking(cx, &shell));
    assert_eq!(count(), 1);
    let output = demo::routes().output().map(|device| device.label.clone());
    assert!(output.is_some(), "la demostración suena por algún sitio");
    shell.read_with(cx, |shell, _| {
        assert!(shell.peeks(), "hay algo que enseñar");
        assert_eq!(shell.state().sound.level.percent(), 50);
        let known = shell.state().routes.output();
        assert_eq!(
            known.map(|device| device.label.clone()),
            output,
            "y sabe por dónde suena"
        );
    });

    wait(cx, GLANCE - A_MOMENT);
    assert!(peeking(cx, &shell), "aún no pasó su momento");
    wait(cx, A_MOMENT * 2);
    assert!(!peeking(cx, &shell));
    assert_eq!(count(), 2);
    shell.read_with(cx, |shell, _| assert!(!shell.peeks()));
}

/// Quien pulsa la tecla lo ve al momento: el volumen se lee en cuanto el sistema avisa, sin
/// esperar a que acabe la ráfaga de avisos. Lo demás sí espera.
#[gpui::test]
fn the_volume_is_read_as_soon_as_the_system_says_it_changed(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = awake(cx, rig.services());
    rig.sound.set_level(Level::new(0.5)).expect("teclas");
    rig.wifi.set_enabled(false).expect("apagar el Wi-Fi");
    cx.run_until_parked();
    assert!(peeking(cx, &shell), "sin que pase el tiempo");
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.state().sound.level.percent(), 50);
        assert!(shell.state().wifi.is_on(), "el Wi-Fi aún no se ha leído");
    });
    wait(cx, SETTLE);
    shell.read_with(cx, |shell, _| assert!(!shell.state().wifi.is_on()));
    assert!(peeking(cx, &shell), "y releerlo no lo quita");
}

/// Al entrar en la sesión el sonido se monta a la vez que el escritorio: aparecen las salidas, se
/// elige una y se le pone el volumen de la última vez. El escritorio se entera, pero eso no asoma.
/// Una tecla, sí; y pasado el arranque, todo.
#[gpui::test]
fn while_the_sound_settles_at_startup_its_changes_do_not_peek(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    keys(cx, &rig.sound, 30);
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.state().sound.level.percent(), 30, "se entera");
    });
    assert!(!peeking(cx, &shell), "pero recién arrancado no asoma");
    wait(cx, SETTLING - A_MOMENT * 2);
    keys(cx, &rig.sound, 35);
    assert!(!peeking(cx, &shell), "ni al final del arranque");

    press(cx, &shell, Nudge::Up);
    assert!(peeking(cx, &shell), "una tecla sí lo enseña");
    wait(cx, GLANCE + A_MOMENT);
    assert!(!peeking(cx, &shell));

    keys(cx, &rig.sound, 60);
    assert!(
        peeking(cx, &shell),
        "y pasado el arranque, lo de fuera asoma"
    );
}

/// Cada cambio le da su momento entero otra vez: con la tecla pulsada no se va.
#[gpui::test]
fn every_change_gives_it_its_whole_moment_again(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = awake(cx, rig.services());
    keys(cx, &rig.sound, 50);
    wait(cx, GLANCE - A_MOMENT);
    keys(cx, &rig.sound, 55);
    wait(cx, GLANCE - A_MOMENT);
    assert!(peeking(cx, &shell), "el segundo cambio lo alargó");
    wait(cx, A_MOMENT * 2);
    assert!(!peeking(cx, &shell));
}

/// Silenciarlo desde fuera también es un cambio. Que el sistema repita lo que ya se sabía, no.
#[gpui::test]
fn muting_from_outside_peeks_and_hearing_the_same_again_does_not(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = awake(cx, rig.services());
    keys(cx, &rig.sound, demo::sound().level.percent());
    assert!(!peeking(cx, &shell), "es lo que ya había");

    rig.sound.set_muted(true).expect("silenciar");
    settle(cx);
    assert!(peeking(cx, &shell));
}

/// Con su deslizador a la vista es él quien enseña el cambio: nada asoma. Con el panel de
/// control en un detalle que no lo lleva, o con otro panel abierto, sí.
#[gpui::test]
fn with_its_slider_on_screen_the_volume_does_not_peek(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = awake(cx, rig.services());
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::ControlCenter, cx));
    keys(cx, &rig.sound, 50);
    assert!(
        !peeking(cx, &shell),
        "el panel de control lleva el deslizador"
    );

    shell.update(cx, |shell, cx| shell.show_detail(Some(Detail::Sound), cx));
    keys(cx, &rig.sound, 55);
    assert!(!peeking(cx, &shell), "y el detalle del sonido también");

    shell.update(cx, |shell, cx| shell.show_detail(Some(Detail::Wifi), cx));
    keys(cx, &rig.sound, 60);
    assert!(peeking(cx, &shell), "en el del Wi-Fi no hay deslizador");
    wait(cx, GLANCE + A_MOMENT);
    assert!(!peeking(cx, &shell));

    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::Notifications, cx));
    keys(cx, &rig.sound, 65);
    assert!(peeking(cx, &shell), "ni en el centro de notificaciones");
}

/// Abrir el panel de control lo recoge al momento: su deslizador ya dice lo mismo. Abrir otro
/// panel, no.
#[gpui::test]
fn opening_the_control_center_puts_it_away_at_once(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = awake(cx, rig.services());
    keys(cx, &rig.sound, 50);
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::SystemMenu, cx));
    assert!(
        peeking(cx, &shell),
        "el menú del sistema no lleva deslizador"
    );

    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::ControlCenter, cx));
    assert!(!peeking(cx, &shell));
    // Y lo que le quedaba de momento ya no cuenta: al cerrar el panel no vuelve.
    shell.update(cx, |shell, cx| shell.close_panels(cx));
    wait(cx, GLANCE + A_MOMENT);
    assert!(!peeking(cx, &shell));
}

/// Un toque a sus teclas pedido con una orden: mueve el volumen de cinco en cinco y lo enseña.
#[gpui::test]
fn a_nudge_moves_the_volume_five_points_and_shows_it(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    let before = demo::sound().level.percent();
    let heard = |rig: &Rig| rig.sound.read().expect("leer el volumen");

    press(cx, &shell, Nudge::Up);
    assert!(peeking(cx, &shell));
    assert_eq!(heard(&rig).level.percent(), before + 5);
    press(cx, &shell, Nudge::Down);
    press(cx, &shell, Nudge::Down);
    assert_eq!(heard(&rig).level.percent(), before - 5);
    press(cx, &shell, Nudge::Mute);
    assert!(heard(&rig).muted);
    press(cx, &shell, Nudge::Mute);
    assert!(!heard(&rig).muted, "otro toque le devuelve la voz");

    wait(cx, GLANCE + A_MOMENT);
    assert!(!peeking(cx, &shell), "y pasado su momento se va");
}

/// En el tope no hay nada que cambiar, pero quien pulsa la tecla ve dónde está.
#[gpui::test]
fn a_nudge_shows_the_volume_even_when_it_cannot_go_further(cx: &mut TestAppContext) {
    let top = Sound {
        level: Level::new(1.0),
        muted: false,
    };
    let mut rig = Rig::new();
    rig.sound = Arc::new(MemorySound::new(top));
    let shell = start(cx, rig.services(), Mode::Desktop);
    press(cx, &shell, Nudge::Up);
    assert!(peeking(cx, &shell));
    assert_eq!(rig.sound.read().expect("leer el volumen"), top);
}

/// Mover su deslizador no lo hace asomar, ni siquiera si el panel se cierra antes de que el
/// sistema conteste: lo que vuelve es el eco de lo que él mismo escribió.
#[gpui::test]
fn moving_its_own_slider_does_not_make_it_peek(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = awake(cx, rig.services());
    shell.update(cx, |shell, cx| {
        shell.toggle_panel(Panel::ControlCenter, cx);
        shell.set_volume(Level::new(0.8), cx);
        shell.close_panels(cx);
    });
    settle(cx);
    assert_eq!(rig.sound.read().expect("leer").level.percent(), 80);
    assert!(!peeking(cx, &shell));

    shell.update(cx, |shell, cx| {
        shell.toggle_panel(Panel::ControlCenter, cx);
        shell.toggle_mute(cx);
        shell.close_panels(cx);
    });
    settle(cx);
    assert!(rig.sound.read().expect("leer").muted);
    assert!(!peeking(cx, &shell), "ni silenciarlo desde su pieza");
}

/// Un sonido que tarda en contestar, como el del arranque de la sesión.
struct LateSound {
    up: AtomicBool,
    inner: MemorySound,
}

impl SoundPort for LateSound {
    fn read(&self) -> Result<Sound, ServiceError> {
        if self.up.load(Ordering::Relaxed) {
            self.inner.read()
        } else {
            Err(ServiceError::Missing("wpctl".to_string()))
        }
    }

    fn set_level(&self, level: Level) -> Result<(), ServiceError> {
        self.inner.set_level(level)
    }

    fn set_muted(&self, muted: bool) -> Result<(), ServiceError> {
        self.inner.set_muted(muted)
    }

    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError> {
        self.inner.watch(changed)
    }
}

/// Si al arrancar no se pudo leer el sonido, lo primero que se lea después no es un cambio: es
/// enterarse de cómo estaba. Al iniciar la sesión no asoma nada.
#[gpui::test]
fn the_first_reading_after_a_silence_is_not_a_change(cx: &mut TestAppContext) {
    let sound = Arc::new(LateSound {
        up: AtomicBool::new(false),
        inner: MemorySound::new(demo::sound()),
    });
    let mut services = Rig::new().services();
    services.sound = sound.clone();
    let (state, problems) = State::read(&services);
    assert_eq!(problems.len(), 1, "{problems:?}");
    let shell = cx.new(|cx| Shell::new(services, state, Mode::Desktop, cx));
    // Pasado el arranque: aquí lo que calla el cambio es no haberlo leído nunca.
    wait(cx, SETTLING);

    sound.up.store(true, Ordering::Relaxed);
    keys(cx, &sound.inner, 30);
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.state().sound.level.percent(), 30, "ya se sabe");
    });
    assert!(!peeking(cx, &shell), "enterarse no es ver un cambio");

    keys(cx, &sound.inner, 35);
    assert!(peeking(cx, &shell), "el siguiente sí lo es");
}
