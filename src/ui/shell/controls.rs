//! Lo que hacen los controles del panel: cambian el sistema de verdad.

use gpui::{AppContext as _, Context};

use super::Shell;
use super::state::Signal;
use crate::domain::layout::Control;
use crate::domain::media::Transport;
use crate::domain::power::{ARMED_FOR, PowerAction};
use crate::domain::settings::Settings;
use crate::domain::sound::{self, Level, Sound};
use crate::domain::theme::{Appearance, BarStyle, ThemeKind};
use crate::domain::voice::Kind;

impl Shell {
    pub fn set_theme(&mut self, theme: ThemeKind, cx: &mut Context<Self>) {
        self.choose(
            Settings {
                theme,
                ..self.state.settings
            },
            cx,
        );
    }

    pub fn set_menu_bar(&mut self, menu_bar: BarStyle, cx: &mut Context<Self>) {
        self.choose(
            Settings {
                menu_bar,
                ..self.state.settings
            },
            cx,
        );
    }

    /// Cambia la elección y la guarda. Si no se puede guardar, lo avisa en el menú del sistema.
    pub(super) fn choose(&mut self, settings: Settings, cx: &mut Context<Self>) {
        if settings == self.state.settings {
            return;
        }
        self.state.settings = settings;
        self.notice = self
            .services
            .settings
            .save(settings)
            .err()
            .map(|error| error.to_string().into());
        cx.notify();
    }

    /// Pone el sistema entero en claro o en oscuro.
    pub fn set_appearance(&mut self, appearance: Appearance, cx: &mut Context<Self>) {
        if self.state.appearance == appearance {
            return;
        }
        self.state.appearance = appearance;
        self.ask(
            Control::DarkMode,
            Signal::ColorScheme,
            cx,
            move |services| services.color_scheme.set(appearance),
        );
    }

    /// Lo que hace un control del panel al pulsarlo.
    pub fn flip(&mut self, control: Control, cx: &mut Context<Self>) {
        match control {
            Control::Wifi if self.state.wifi.is_available() => {
                let on = !self.state.wifi.is_on();
                self.state.wifi = self.state.wifi.switched();
                self.ask(control, Signal::Wifi, cx, move |services| {
                    services.wifi.set_enabled(on)
                });
            }
            Control::Bluetooth if self.state.bluetooth.is_available() => {
                let on = !self.state.bluetooth.is_on();
                self.state.bluetooth = self.state.bluetooth.switched();
                self.ask(control, Signal::Bluetooth, cx, move |services| {
                    services.bluetooth.set_enabled(on)
                });
            }
            Control::Quiet => self.set_quiet(!self.state.center.is_quiet(), cx),
            Control::DarkMode => self.set_appearance(self.state.appearance.opposite(), cx),
            Control::Dictation => self.press_voice(Kind::Dictation, cx),
            Control::Meeting => self.press_voice(Kind::Meeting, cx),
            // Lo que no se enciende ni se apaga: una radio que el equipo no tiene, y los que
            // llevan sus propios botones o se abren para enseñar su detalle.
            Control::Wifi
            | Control::Bluetooth
            | Control::NowPlaying
            | Control::Sound
            | Control::Capture => {}
        }
    }

    /// La orden de apagar o reiniciar que espera su segunda pulsación.
    pub fn armed(&self) -> Option<PowerAction> {
        self.armed
    }

    /// Apagar o reiniciar pide dos pulsaciones: la primera arma su renglón unos segundos y la
    /// segunda lo hace. Con el menú abierto con solo pasar el puntero, un clic suelto no apaga.
    pub fn power(&mut self, action: PowerAction, cx: &mut Context<Self>) {
        cx.notify();
        if self.armed != Some(action) {
            self.armed = Some(action);
            self.disarm = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(ARMED_FOR).await;
                // Si el escritorio ya se cerró no queda nada que desarmar.
                this.update(cx, |shell, cx| {
                    shell.armed = None;
                    cx.notify();
                })
                .ok();
            }));
            return;
        }
        self.armed = None;
        self.disarm = None;
        self.notice = None;
        let power = self.services.power.clone();
        cx.spawn(async move |this, cx| {
            let done = cx.background_spawn(async move { power.run(action) }).await;
            let Err(error) = done else {
                return;
            };
            eprintln!("linux-control-panel: {error}");
            // Si el escritorio ya se cerró no queda dónde avisar.
            this.update(cx, |shell, cx| {
                shell.notice = Some(error.to_string().into());
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn transport(&mut self, action: Transport, cx: &mut Context<Self>) {
        let Some(track) = &mut self.state.media else {
            return;
        };
        if action == Transport::PlayPause {
            track.playing = !track.playing;
        }
        self.ask(Control::NowPlaying, Signal::Media, cx, move |services| {
            services.media.send(action)
        });
    }

    pub fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        let muted = !self.state.sound.muted;
        self.state.sound.muted = muted;
        self.ask(Control::Sound, Signal::Sound, cx, move |services| {
            services.sound.set_muted(muted)
        });
    }

    /// Lleva el volumen a `level`. Se puede llamar muchas veces seguidas, como al arrastrar: se
    /// ve al momento y al sistema solo se le escribe el último valor pendiente.
    pub fn set_volume(&mut self, level: Level, cx: &mut Context<Self>) {
        let was = self.state.sound;
        let now = Sound {
            level,
            muted: was.muted && level.get() == 0.0,
        };
        if now == was {
            return;
        }
        self.state.sound = now;
        let unmute = was.muted && !now.muted;
        let pending_unmute = self.volume_wanted.is_some_and(|(_, unmute)| unmute);
        self.volume_wanted = Some((level, unmute || pending_unmute));
        cx.notify();
        if self.volume_writer.is_some() {
            return;
        }
        let port = self.services.sound.clone();
        self.volume_writer = Some(cx.spawn(async move |this, cx| {
            let mut failed = None;
            while let Ok(Some((level, unmute))) =
                this.update(cx, |shell, _| shell.volume_wanted.take())
            {
                let port = port.clone();
                let was = Sound {
                    level,
                    muted: unmute,
                };
                let done = cx
                    .background_spawn(async move { sound::turn(&*port, was, level) })
                    .await;
                failed = done.err();
            }
            // Ya no queda nada por escribir: se lee cómo quedó el sistema.
            this.update(cx, |shell, cx| {
                if let Some(writer) = shell.volume_writer.take() {
                    writer.detach();
                }
                if let Some(error) = failed {
                    shell.fail(Control::Sound, &error, cx);
                }
                shell.reread(Signal::Sound, cx);
            })
            .ok();
        }));
    }
}
