//! Las constantes del equipo. El procesador y la memoria se leen de `/proc`; los discos, de
//! `df`; la gráfica, de `nvidia-smi` si es NVIDIA o de `/sys` si su controlador lo dice ahí,
//! como hacen las AMD; y la temperatura del procesador, de su sensor en `/sys`.

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use super::shared::process;
use crate::domain::shared::service::Watch;
use crate::domain::vitals::{
    self, Chip, DF_COLUMNS, Disk, EVERY, Gpu, NVIDIA_FIELDS, Ticks, Vitals, VitalsPort,
};

mod chip;
#[cfg(test)]
mod tests;

/// Lo que se espera entre las dos primeras miradas al procesador: su carga es lo que trabajó
/// entre una y otra.
const FIRST_LOOK: Duration = Duration::from_millis(150);
/// Cada cuánto se vuelven a mirar los discos: se llenan despacio, y mirarlos es lanzar un
/// programa.
const DISKS_EVERY: Duration = Duration::from_secs(30);
/// Con qué se le pone un límite a `df`, y cuántos segundos: un disco que no contesta lo dejaría
/// esperando para siempre.
const LIMIT: [&str; 2] = ["timeout", "5"];
/// Discos que se enseñan, como mucho.
const DISKS: usize = 4;
/// Veces seguidas que `nvidia-smi` puede cerrarse sin decir nada antes de dejar de lanzarlo.
const GIVE_UP: u8 = 3;

/// Un candado envenenado solo dice que otro hilo falló con él cogido: el dato sigue ahí.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct SystemVitals {
    proc: PathBuf,
    sys: PathBuf,
    /// La carpeta del usuario: su disco es el que dice la barra.
    home: Option<String>,
    df: String,
    nvidia: String,
    /// Qué procesador es: no cambia, se lee la primera vez que hace falta.
    chip: OnceLock<Chip>,
    /// El archivo que dice su temperatura, si tiene sensor: se busca una vez.
    sensor: OnceLock<Option<PathBuf>>,
    state: Mutex<State>,
    /// Lo último que dijo `nvidia-smi`, que va contando por su cuenta.
    told: Arc<Mutex<Told>>,
}

#[derive(Default)]
struct State {
    /// Los contadores del procesador de la última vez.
    ticks: Vec<Ticks>,
    disks: Option<(Instant, Vec<Disk>)>,
    /// Quien sigue a `nvidia-smi`, si está en marcha, y si ya se intentó lanzarlo.
    stream: Option<Watch>,
    tried: bool,
    /// Ya nadie mira: una lectura que quedara a medias no vuelve a poner nada en marcha.
    resting: bool,
}

/// Lo que va diciendo `nvidia-smi`.
#[derive(Debug, Default, PartialEq)]
struct Told {
    gpu: Option<Gpu>,
    /// Veces seguidas que se cerró sin haber dicho nada que se entienda.
    silent: u8,
}

impl Told {
    /// Llega una línea suya. Una vacía es que se cerró y se le ha vuelto a lanzar.
    fn hear(&mut self, line: &str) {
        self.gpu = vitals::nvidia(line);
        if self.gpu.is_some() {
            self.silent = 0;
        } else if line.is_empty() {
            self.silent = self.silent.saturating_add(1);
        }
    }

    /// Si ya no merece la pena seguir lanzándolo.
    fn is_hopeless(&self) -> bool {
        self.silent >= GIVE_UP
    }
}

impl SystemVitals {
    /// Las del equipo en el que corre.
    pub fn new() -> Self {
        Self::at(
            PathBuf::from("/proc"),
            PathBuf::from("/sys"),
            std::env::var("HOME").ok(),
            "df",
            "nvidia-smi",
        )
    }

    /// Como [`SystemVitals::new`], leyendo de otras carpetas y con otros programas.
    fn at(proc: PathBuf, sys: PathBuf, home: Option<String>, df: &str, nvidia: &str) -> Self {
        Self {
            proc,
            sys,
            home,
            df: df.to_string(),
            nvidia: nvidia.to_string(),
            chip: OnceLock::new(),
            sensor: OnceLock::new(),
            state: Mutex::new(State::default()),
            told: Arc::new(Mutex::new(Told::default())),
        }
    }

    fn ticks(&self) -> Vec<Ticks> {
        fs::read_to_string(self.proc.join("stat"))
            .map(|stat| vitals::ticks(&stat))
            .unwrap_or_default()
    }

    /// Pone a `nvidia-smi` a contar cada poco, si no lo está ya y aún hay quien mire.
    fn follow_gpu(&self) {
        let mut state = locked(&self.state);
        if locked(&self.told).is_hopeless() {
            state.stream = None;
        }
        if state.tried || state.resting {
            return;
        }
        state.tried = true;
        *locked(&self.told) = Told::default();
        let told = self.told.clone();
        let every = EVERY.as_millis().to_string();
        let query = format!("--query-gpu={NVIDIA_FIELDS}");
        let args = [
            "--id=0",
            &query,
            "--format=csv,noheader,nounits",
            "-lms",
            &every,
        ];
        // Sin el programa no hay gráfica NVIDIA que mirar: queda lo que diga `/sys`.
        state.stream =
            process::follow(&self.nvidia, &args, move |line| locked(&told).hear(line)).ok();
    }

    fn gpu(&self) -> Option<Gpu> {
        // Lo que dijera un `nvidia-smi` que ya no está en marcha no cuenta.
        let following = locked(&self.state).stream.is_some();
        let told = following.then(|| locked(&self.told).gpu.clone()).flatten();
        told.or_else(|| self.sysfs_gpu())
    }

    /// La primera gráfica que diga en `/sys` cuánto trabaja.
    fn sysfs_gpu(&self) -> Option<Gpu> {
        let number = |path: PathBuf| fs::read_to_string(path).ok()?.trim().parse::<f64>().ok();
        let mut cards: Vec<PathBuf> = fs::read_dir(self.sys.join("class/drm"))
            .ok()?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            // `card0`, no sus salidas (`card0-DP-1`).
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("card") && !name.contains('-'))
            })
            .collect();
        cards.sort();
        cards.into_iter().find_map(|card| {
            let device = card.join("device");
            let busy = number(device.join("gpu_busy_percent"))?;
            let memory = number(device.join("mem_info_vram_used"))
                .zip(number(device.join("mem_info_vram_total")))
                .map(|(used, total)| (used as u64, total as u64));
            // La temperatura la da su sensor, en milésimas de grado.
            let temperature = fs::read_dir(device.join("hwmon")).ok().and_then(|sensors| {
                sensors
                    .filter_map(Result::ok)
                    .find_map(|sensor| number(sensor.path().join("temp1_input")))
            });
            Some(Gpu {
                name: String::new(),
                busy: (busy / 100.0).clamp(0.0, 1.0) as f32,
                memory,
                temperature: temperature.map(|millis| (millis / 1000.0) as f32),
            })
        })
    }

    fn disks(&self) -> Vec<Disk> {
        if let Some((when, disks)) = &locked(&self.state).disks
            && when.elapsed() < DISKS_EVERY
        {
            return disks.clone();
        }
        let columns = format!("--output={DF_COLUMNS}");
        // Solo los discos de este equipo (`-l`). Si `df` no está o no contesta, el monitor sigue
        // con lo demás y sin discos.
        let listed = process::said(LIMIT[0], &[LIMIT[1], &self.df, "-l", "-B1", &columns])
            .unwrap_or_default();
        let mut disks: Vec<Disk> = vitals::disks(&listed)
            .into_iter()
            .map(|(source, disk)| Disk {
                solid: self.is_solid(&source),
                ..disk
            })
            .collect();
        // El de la carpeta del usuario va delante: es el que dice la barra.
        let mounts = disks.iter().map(|disk| disk.mount.as_str());
        if let Some(home) = &self.home
            && let Some(index) = vitals::holding(mounts, home)
        {
            let own = disks.remove(index);
            disks.insert(0, own);
        }
        disks.truncate(DISKS);
        locked(&self.state).disks = Some((Instant::now(), disks.clone()));
        disks
    }

    /// Si el dispositivo `source` es de estado sólido: lo dice `/sys`.
    fn is_solid(&self, source: &str) -> Option<bool> {
        // Un nombre de `/dev/mapper` es un enlace al dispositivo de verdad.
        let device = fs::canonicalize(source).unwrap_or_else(|_| PathBuf::from(source));
        let block = self.sys.join("class/block").join(device.file_name()?);
        let flag = fs::read_to_string(block.join("queue/rotational"))
            .or_else(|_| {
                // Una partición no lo dice: lo dice su disco, que en `/sys` es la carpeta que la
                // contiene.
                let part = fs::canonicalize(&block)?;
                let disk = part.parent().unwrap_or(&part);
                fs::read_to_string(disk.join("queue/rotational"))
            })
            .ok()?;
        match flag.trim() {
            "0" => Some(true),
            "1" => Some(false),
            _ => None,
        }
    }
}

impl Default for SystemVitals {
    fn default() -> Self {
        Self::new()
    }
}

impl VitalsPort for SystemVitals {
    fn read(&self) -> Vitals {
        let before = {
            let mut state = locked(&self.state);
            state.resting = false;
            std::mem::take(&mut state.ticks)
        };
        // La gráfica va contando por su cuenta: se le pide lo primero, para que cuando se la
        // mire ya haya dicho algo.
        self.follow_gpu();
        let mut now = self.ticks();
        let mut cpu = vitals::cpu(&before, &now);
        if before.is_empty() && !now.is_empty() {
            // La primera vez no hay con qué comparar: se mira dos veces seguidas.
            thread::sleep(FIRST_LOOK);
            let again = self.ticks();
            cpu = vitals::cpu(&now, &again);
            now = again;
        }
        // Los contadores dicen cuánto trabaja; qué procesador es y su temperatura van aparte.
        let cpu = cpu.map(|cpu| {
            let chip = self.chip.get_or_init(|| chip::chip(&self.proc));
            let sensor = self.sensor.get_or_init(|| chip::sensor(&self.sys));
            cpu.known_as(chip, sensor.as_deref().and_then(chip::temperature))
        });
        let disks = self.disks();
        let memory = fs::read_to_string(self.proc.join("meminfo"))
            .ok()
            .and_then(|meminfo| vitals::memory(&meminfo));
        let gpu = self.gpu();
        let mut state = locked(&self.state);
        if !state.resting {
            state.ticks = now;
        }
        Vitals {
            cpu,
            memory,
            gpu,
            disks,
        }
    }

    fn rest(&self) {
        let mut state = locked(&self.state);
        state.resting = true;
        state.ticks.clear();
        // Al soltarlo se para `nvidia-smi`.
        state.stream = None;
        state.tried = false;
        drop(state);
        *locked(&self.told) = Told::default();
    }
}
