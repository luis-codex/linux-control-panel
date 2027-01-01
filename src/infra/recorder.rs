//! La grabación de la pantalla, con `gpu-screen-recorder`. Se le para con SIGINT, que es como
//! cierra bien el vídeo.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::domain::clock::ClockPort;
use crate::domain::recording::{Quality, Recording};
use crate::domain::screen::RecorderPort;
use crate::domain::shared::service::ServiceError;
use crate::infra::shared::{notify, process, slurp};

#[cfg(test)]
mod tests;

const PROGRAM: &str = "gpu-screen-recorder";
/// Lo que suena en el equipo y el micrófono, como los llama el grabador.
const SYSTEM_AUDIO: &str = "default_output";
const MICROPHONE: &str = "default_input";
/// De util-linux. Con él, el núcleo le manda SIGINT al grabador si este proceso muere sin poder
/// pararlo: cierra el vídeo en vez de quedarse grabando para siempre.
const LEASH: [&str; 4] = ["setpriv", "--pdeathsig", "INT", "--"];
/// Lo que se espera para ver si arranca: si no puede grabar se cierra enseguida.
const STARTS_IN: Duration = Duration::from_millis(500);
/// Lo que se le da para cerrar el vídeo antes de matarlo.
const STOPS_IN: Duration = Duration::from_secs(5);
/// En nombre de quién se avisa.
const APP: &str = "Grabación de pantalla";
const SAVED: &str = "Grabación guardada";
const CANNOT_RECORD: &str = "No se pudo grabar la pantalla";
const STOPPED_ALONE: &str = "La grabación se paró sola";
/// De lo que dice el grabador, cuánto se le enseña al usuario como mucho.
const SAID_AT_MOST: usize = 200;

/// Por dónde va una grabación. La cambian quien la arranca, quien la para y el hilo que
/// espera al grabador: así se sabe si se cerró porque se le pidió o por su cuenta.
const STARTING: u8 = 0;
const RUNNING: u8 = 1;
const STOPPING: u8 = 2;
const ENDED: u8 = 3;

/// A quién se le cuenta lo que pasa con una grabación: un titular y su detalle.
type Announce = Arc<dyn Fn(&str, &str) + Send + Sync>;

/// Una grabación en marcha.
struct Run {
    pid: u32,
    path: PathBuf,
    started: Instant,
    /// Avisa cuando el grabador se cierra.
    ended: Receiver<()>,
    phase: Arc<AtomicU8>,
}

impl Run {
    fn is_alive(&self) -> bool {
        self.phase.load(Ordering::SeqCst) != ENDED
    }
}

pub struct GsrRecorder {
    /// El programa que graba.
    program: String,
    /// Carpeta donde se guardan los vídeos.
    folder: PathBuf,
    /// Donde el grabador deja escrito lo que le pasa: de ahí sale el porqué cuando falla.
    log: PathBuf,
    clock: Arc<dyn ClockPort>,
    /// Si el programa está instalado. Se mira una vez: se pregunta en cada pintado.
    available: bool,
    announce: Announce,
    /// Lo tiene quien está arrancando una grabación: así nunca hay dos a la vez.
    starting: Mutex<()>,
    run: Mutex<Option<Run>>,
}

/// Un candado envenenado solo dice que otro hilo falló con él cogido: el dato sigue ahí.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Como llama el grabador a cada calidad.
const fn preset(quality: Quality) -> &'static str {
    match quality {
        Quality::Medium => "medium",
        Quality::High => "high",
        Quality::VeryHigh => "very_high",
        Quality::Ultra => "ultra",
    }
}

/// De dónde se graba el sonido. Lo del equipo y el micrófono van juntos en una sola pista:
/// así suenan los dos en cualquier reproductor.
fn audio(how: Recording) -> Option<String> {
    match (how.system_audio, how.microphone) {
        (true, true) => Some(format!("{SYSTEM_AUDIO}|{MICROPHONE}")),
        (true, false) => Some(SYSTEM_AUDIO.to_string()),
        (false, true) => Some(MICROPHONE.to_string()),
        (false, false) => None,
    }
}

/// Con qué se llama al grabador para grabar en `output`, como diga `how`, la pantalla entera
/// o, si se da, la zona `region`, escrita como `ANCHOxALTO+X+Y`.
pub fn arguments(region: Option<&str>, how: Recording, output: &str) -> Vec<String> {
    let mut words: Vec<String> = match region {
        Some(region) => vec!["-w", "region", "-region", region],
        None => vec!["-w", "screen"],
    }
    .into_iter()
    .map(str::to_string)
    .collect();
    let fps = how.fps.get().to_string();
    words.extend(["-f", &fps, "-q", preset(how.quality)].map(str::to_string));
    if let Some(sources) = audio(how) {
        words.extend(["-a".to_string(), sources]);
    }
    words.extend(["-o", output].map(str::to_string));
    words
}

/// Lo último de lo que se quejó el grabador en `log`: por qué no pudo seguir.
fn complaint(log: &Path) -> Option<String> {
    let said = fs::read_to_string(log).ok()?;
    said.lines()
        .rev()
        .map(str::trim)
        .find(|line| {
            let line = line.to_lowercase();
            line.contains("error") || line.contains("fail")
        })
        .map(|line| line.chars().take(SAID_AT_MOST).collect())
}

/// Qué decir de una grabación que se paró sin que se le pidiera: por qué, si lo dijo, o qué dejó.
fn farewell(log: &Path, video: &Path) -> String {
    complaint(log).unwrap_or_else(|| match video.file_name() {
        Some(name) if video.is_file() => format!("{} quedó guardado", name.to_string_lossy()),
        _ => "No dejó ningún vídeo".to_string(),
    })
}

impl GsrRecorder {
    pub fn new(folder: PathBuf, clock: Arc<dyn ClockPort>) -> Self {
        let log = std::env::var_os("XDG_RUNTIME_DIR")
            .map_or_else(std::env::temp_dir, PathBuf::from)
            .join("linux-control-panel-grabacion.log");
        Self {
            program: PROGRAM.to_string(),
            folder,
            log,
            clock,
            available: process::find_program(PROGRAM).is_some(),
            announce: Arc::new(|summary, body| notify::send(APP, summary, body, None)),
            starting: Mutex::new(()),
            run: Mutex::new(None),
        }
    }

    /// La carpeta `Screencasts` dentro de los vídeos del usuario.
    pub fn default_folder() -> PathBuf {
        let videos = process::run("xdg-user-dir", &["VIDEOS"])
            .ok()
            .map(|said| PathBuf::from(said.trim()))
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Videos")
            });
        videos.join("Screencasts")
    }

    fn failed(&self, detail: impl Into<String>) -> ServiceError {
        ServiceError::Failed {
            command: self.program.clone(),
            detail: detail.into(),
        }
    }

    /// Lanza el grabador y espera a ver que sigue en marcha. `false`: se canceló al marcar la zona.
    fn launch(&self, region: bool, how: Recording) -> Result<bool, ServiceError> {
        if self.is_recording() {
            return Ok(true);
        }
        if !self.available {
            return Err(ServiceError::Missing(self.program.clone()));
        }
        let region = match region {
            false => None,
            true => match slurp::pick(slurp::SIZE_FIRST, None)? {
                Some(region) => Some(region),
                None => return Ok(false),
            },
        };
        fs::create_dir_all(&self.folder).map_err(|error| ServiceError::Failed {
            command: format!("crear {}", self.folder.display()),
            detail: error.to_string(),
        })?;
        let path = self
            .folder
            .join(format!("{}.mp4", self.clock.now().stamp()));
        let mut words: Vec<String> = Vec::new();
        if process::find_program(LEASH[0]).is_some() {
            words.extend(LEASH.map(str::to_string));
        }
        words.push(self.program.clone());
        words.extend(arguments(region.as_deref(), how, &path.to_string_lossy()));
        // Sin dónde escribirlo, lo que diga el grabador se pierde: graba igual.
        let said = File::create(&self.log).map_or_else(|_| Stdio::null(), Stdio::from);
        let phase = Arc::new(AtomicU8::new(STARTING));
        let (started, starting) = mpsc::channel();
        let (ending, ended) = mpsc::channel();
        let watched = (
            phase.clone(),
            self.announce.clone(),
            self.log.clone(),
            path.clone(),
        );
        // El grabador lo lanza un hilo que vive lo que él: la correa de arriba lo ata a quien
        // lo lanzó, y un hilo de paso se lo llevaría por delante al acabar.
        thread::Builder::new()
            .name("grabacion".to_string())
            .spawn(move || {
                let child = Command::new(&words[0])
                    .args(&words[1..])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(said)
                    .spawn();
                // Si ya nadie escucha es que el escritorio se cerró: no queda a quién contárselo.
                // Y de una espera que falla no se saca nada: el grabador ya no está.
                match child {
                    Ok(mut child) => {
                        let _ = started.send(Ok(child.id()));
                        let _ = child.wait();
                        let (phase, announce, log, path) = watched;
                        let alone = phase.swap(ENDED, Ordering::SeqCst) == RUNNING;
                        let _ = ending.send(());
                        if alone {
                            announce(STOPPED_ALONE, &farewell(&log, &path));
                        }
                    }
                    Err(error) => {
                        let _ = started.send(Err(error));
                    }
                }
            })
            .map_err(|error| self.failed(error.to_string()))?;
        let pid = match starting.recv() {
            Ok(Ok(pid)) => pid,
            Ok(Err(error)) => return Err(self.failed(error.to_string())),
            Err(_) => return Err(self.failed("no llegó a arrancar")),
        };
        let closed = !matches!(
            ended.recv_timeout(STARTS_IN),
            Err(RecvTimeoutError::Timeout)
        );
        // Desde aquí, si se cierra sin que se le pida, lo cuenta el hilo que lo espera.
        let running = phase.compare_exchange(STARTING, RUNNING, Ordering::SeqCst, Ordering::SeqCst);
        if closed || running.is_err() {
            let why = complaint(&self.log);
            return Err(
                self.failed(why.unwrap_or_else(|| "se cerró nada más arrancar".to_string()))
            );
        }
        *locked(&self.run) = Some(Run {
            pid,
            path,
            started: Instant::now(),
            ended,
            phase,
        });
        Ok(true)
    }

    /// Para lo que se esté grabando y dice dónde quedó el vídeo, sin avisar a nadie.
    fn halt(&self) -> Result<Option<PathBuf>, ServiceError> {
        let Some(run) = locked(&self.run).take() else {
            return Ok(None);
        };
        // Pudo cerrarse solo: entonces no hay a quién parar, y el vídeo es el que haya.
        let stopping =
            run.phase
                .compare_exchange(RUNNING, STOPPING, Ordering::SeqCst, Ordering::SeqCst);
        if stopping.is_ok() {
            let pid = run.pid.to_string();
            // Si justo se cerró él, la señal no encuentra a quién: lo dice la espera de abajo.
            let _ = process::run("kill", &["-INT", &pid]);
            if matches!(
                run.ended.recv_timeout(STOPS_IN),
                Err(RecvTimeoutError::Timeout)
            ) {
                // No cerró el vídeo a tiempo: que al menos no siga grabando.
                process::run("kill", &["-KILL", &pid])?;
            }
        }
        if !run.path.is_file() {
            return Err(self.failed("no dejó ningún vídeo"));
        }
        Ok(Some(run.path))
    }
}

impl RecorderPort for GsrRecorder {
    fn is_available(&self) -> bool {
        self.available
    }

    fn start(&self, region: bool, how: Recording) -> Result<bool, ServiceError> {
        let _starting = locked(&self.starting);
        let started = self.launch(region, how);
        // El panel ya se quitó para dejar ver la pantalla: un fallo se cuenta con un aviso.
        if let Err(error) = &started {
            let why = match error {
                ServiceError::Failed { detail, .. } => detail.clone(),
                other => other.to_string(),
            };
            (self.announce)(CANNOT_RECORD, &why);
        }
        started
    }

    fn stop(&self) -> Result<Option<PathBuf>, ServiceError> {
        let saved = self.halt()?;
        if let Some(path) = &saved {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            (self.announce)(SAVED, &name);
        }
        Ok(saved)
    }

    fn elapsed(&self) -> Option<Duration> {
        let mut run = locked(&self.run);
        // Pudo cerrarse solo: entonces ya no se graba.
        if !run.as_ref().is_some_and(Run::is_alive) {
            *run = None;
        }
        run.as_ref().map(|run| run.started.elapsed())
    }
}

impl Drop for GsrRecorder {
    /// Al cerrarse el escritorio, lo que se estaba grabando se guarda. Sin avisar: quien
    /// enseña los avisos es el mismo escritorio que se está cerrando.
    fn drop(&mut self) {
        if let Err(error) = self.halt() {
            eprintln!("linux-control-panel: la grabación no se pudo parar: {error}");
        }
    }
}
