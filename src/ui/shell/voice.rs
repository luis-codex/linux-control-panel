//! La voz: lo que dicen del dictado y de la reunión sus dos controles del panel y, mientras Hex
//! escucha un dictado, la barra. A Hex se le pregunta cada poco cómo está, sin parar la
//! interfaz, y otra vez nada más pedirle algo.

use gpui::{AppContext as _, Context, Task};

use super::Shell;
use crate::domain::shared::service::ServiceError;
use crate::domain::voice::{EVERY, Face, Kind, REFUSED, Request, STARTING, Voice};

#[derive(Default)]
pub(super) struct Dictaphone {
    /// Quien le pregunta a Hex cada poco cómo está.
    sampler: Option<Task<()>>,
    /// Lo que se le pidió y aún no ha contestado: hasta entonces no se le pide nada más.
    busy: Option<Request>,
    /// Cuántas cosas se le han pedido: lo que se le preguntó antes de la última ya no vale.
    asked: u64,
    /// Si la última vez no contestó: se apunta al dejar de contestar, no cada dos segundos.
    silent: bool,
}

impl Shell {
    /// Lo último que se supo de Hex.
    pub fn voice(&self) -> Voice {
        self.state.voice
    }

    /// Lo que enseña el control de `kind`.
    pub fn voice_face(&self, kind: Kind) -> Face {
        // Mientras Hex arranca porque se pulsó apagado, lo dicen sus dos controles.
        if self.dictaphone.busy == Some(Request::Start) {
            return Face {
                text: STARTING,
                lit: false,
            };
        }
        let face = self.state.voice.face(kind);
        // Lo que Hex no hizo lo dice el control al que se le pidió, encendido o no según quedó.
        if self.is_troubled(kind.control()) {
            return Face {
                text: REFUSED,
                ..face
            };
        }
        face
    }

    /// Si pulsar ahora el control de `kind` le pediría algo a Hex.
    pub fn voice_is_live(&self, kind: Kind) -> bool {
        self.dictaphone.busy.is_none() && self.state.voice.request(kind).is_some()
    }

    /// Si Hex escucha un dictado: la barra lo dice y lo para con un clic.
    pub fn is_dictating(&self) -> bool {
        self.state.voice.is_dictating()
    }

    /// Pone en marcha a quien le pregunta a Hex cada poco cómo está.
    pub(super) fn watch_voice(&mut self, cx: &mut Context<Self>) {
        let port = self.services.voice.clone();
        self.dictaphone.sampler = Some(cx.spawn(async move |this, cx| {
            loop {
                // Con algo pedido y sin contestar, lo que dijera ahora sería de a medias: se le
                // pregunta al acabar.
                let free = this.update(cx, |shell, _| {
                    let voice = &shell.dictaphone;
                    voice.busy.is_none().then_some(voice.asked)
                });
                // Si el escritorio ya se cerró no queda a quién contárselo.
                let Ok(free) = free else {
                    return;
                };
                if let Some(asked) = free {
                    let port = port.clone();
                    let read = cx.background_spawn(async move { port.read() }).await;
                    let told = this.update(cx, |shell, cx| {
                        // Si entre medias se le pidió algo, esto es de antes: no vale.
                        if shell.dictaphone.asked == asked {
                            shell.learn_voice(read, cx);
                        }
                    });
                    if told.is_err() {
                        return;
                    }
                }
                cx.background_executor().timer(EVERY).await;
            }
        }));
    }

    /// Se pulsa el control de `kind`, en el panel o en la barra: a Hex se le pide lo que toque
    /// según esté, sin esperar por él. Lo pedido ya se enseña, y al acabar se le pregunta cómo
    /// quedó de verdad.
    pub(super) fn press_voice(&mut self, kind: Kind, cx: &mut Context<Self>) {
        if self.dictaphone.busy.is_some() {
            return;
        }
        let Some(request) = self.state.voice.request(kind) else {
            return;
        };
        self.dictaphone.busy = Some(request);
        self.dictaphone.asked += 1;
        self.trouble = None;
        self.show_voice(self.state.voice.expecting(request), cx);
        cx.notify();
        let port = self.services.voice.clone();
        cx.spawn(async move |this, cx| {
            let (done, read) = cx
                .background_spawn(async move {
                    let done = port.ask(request);
                    (done, port.read())
                })
                .await;
            // Si el escritorio ya se cerró no queda nada que poner al día.
            this.update(cx, |shell, cx| {
                shell.dictaphone.busy = None;
                if let Err(error) = done {
                    shell.fail(kind.control(), &error, cx);
                }
                shell.learn_voice(read, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Anota lo que Hex contestó. Si no contesta o no se le entiende, sus controles lo dicen.
    fn learn_voice(&mut self, read: Result<Voice, ServiceError>, cx: &mut Context<Self>) {
        let voice = match read {
            Ok(voice) => {
                self.dictaphone.silent = false;
                voice
            }
            Err(error) => {
                if !std::mem::replace(&mut self.dictaphone.silent, true) {
                    eprintln!("linux-control-panel: {error}");
                }
                Voice::Failed
            }
        };
        self.show_voice(voice, cx);
    }

    /// Pone lo que se sabe de Hex, o lo que se espera de él.
    fn show_voice(&mut self, voice: Voice, cx: &mut Context<Self>) {
        if self.state.voice != voice {
            self.state.voice = voice;
            cx.notify();
        }
    }
}
