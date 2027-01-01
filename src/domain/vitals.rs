//! Las constantes vitales del equipo: cuánto trabajan el procesador y la gráfica, y cuánta
//! memoria y cuánto disco quedan. Aquí se entiende lo que el sistema escribe de ellas y se dice
//! como lo enseñan la barra y su panel; quien lo trae es un puerto.

use std::time::Duration;

mod history;
mod processor;
#[cfg(test)]
mod tests;

pub use history::{History, KEPT, SPAN, Trail, lapse};
pub use processor::{
    CPU_SENSORS, Chip, Cpu, Ticks, WHOLE_CHIP, bars, chip, cpu, degrees, model, ticks,
};

/// Cada cuánto se miran.
pub const EVERY: Duration = Duration::from_secs(2);
/// Desde cuánto lleno se avisa de que algo se acaba.
pub const NEARLY_FULL: f32 = 0.9;

const KIB: u64 = 1024;
const MIB: u64 = 1024 * KIB;
const GIB: u64 = 1024 * MIB;

/// La memoria y el intercambio, en bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    pub total: u64,
    pub used: u64,
    pub swap_total: u64,
    pub swap_used: u64,
}

impl Memory {
    pub fn share(&self) -> f32 {
        share(self.used, self.total)
    }

    /// Cuánta hay usada y, si el equipo tiene intercambio, cuánto lleva.
    pub fn note(&self) -> String {
        let mut note = part(self.used, self.total);
        if self.swap_total > 0 {
            note.push_str(" · intercambio ");
            note.push_str(&part(self.swap_used, self.swap_total));
        }
        note
    }
}

/// La gráfica: cuánto trabaja, de 0 a 1, y su memoria, en bytes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gpu {
    pub name: String,
    pub busy: f32,
    /// `None`: no la dice.
    pub memory: Option<(u64, u64)>,
    /// En grados Celsius.
    pub temperature: Option<f32>,
}

impl Gpu {
    /// Cuánto lleva llena su memoria, si la dice.
    pub fn memory_share(&self) -> Option<f32> {
        self.memory.map(|(used, total)| share(used, total))
    }

    /// Su nombre, su temperatura y cuánta memoria de vídeo lleva usada: lo que se sepa.
    pub fn note(&self) -> Option<String> {
        let name = (!self.name.is_empty()).then(|| self.name.clone());
        let temperature = self.temperature.map(|degrees| format!("{degrees:.0} °C"));
        let memory = self
            .memory
            .map(|(used, total)| format!("vídeo {}", part(used, total)));
        let known: Vec<String> = [name, temperature, memory].into_iter().flatten().collect();
        (!known.is_empty()).then(|| known.join(" · "))
    }
}

/// Un disco montado, en bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Disk {
    /// Dónde está montado.
    pub mount: String,
    pub total: u64,
    pub used: u64,
    /// Lo que puede usar aún el usuario: algo menos que lo que no está usado.
    pub free: u64,
    /// Si es de estado sólido. `None`: no se sabe.
    pub solid: Option<bool>,
}

impl Disk {
    /// Cuánto de lo que el usuario puede usar está ya usado, como lo cuenta `df`.
    pub fn share(&self) -> f32 {
        share(self.used, self.used + self.free)
    }

    /// Cuánto lleva usado y cuánto le queda al usuario.
    pub fn note(&self) -> String {
        format!(
            "{} · quedan {}",
            part(self.used, self.total),
            amount(self.free)
        )
    }

    /// Cómo se le llama en la barra.
    pub const fn kind(&self) -> &'static str {
        match self.solid {
            Some(true) => "SSD",
            Some(false) => "HDD",
            None => "DISCO",
        }
    }
}

/// Lo que se sabe del equipo ahora. Lo que no se pudo leer no está.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vitals {
    pub cpu: Option<Cpu>,
    pub memory: Option<Memory>,
    pub gpu: Option<Gpu>,
    /// Los discos, con el de la carpeta del usuario delante.
    pub disks: Vec<Disk>,
}

/// Quien lee las constantes del equipo.
pub trait VitalsPort: Send + Sync {
    /// Lo que se sabe ahora. Se llama cada [`EVERY`]; lo del procesador es desde la vez anterior.
    fn read(&self) -> Vitals;
    /// Ya nadie las mira: suelta lo que tuviera en marcha para leerlas.
    fn rest(&self) {}
    /// Lo que dijeron antes de que nadie mirase, si quien las lee lo guarda. El equipo de verdad
    /// no: sus gráficas empiezan vacías.
    fn past(&self) -> History {
        History::default()
    }
}

fn share(part: u64, whole: u64) -> f32 {
    if whole == 0 {
        return 0.0;
    }
    (part as f64 / whole as f64).clamp(0.0, 1.0) as f32
}

/// Una parte de 0 a 1 como tanto por ciento, sin decimales.
pub fn percent(share: f32) -> u32 {
    (share.clamp(0.0, 1.0) * 100.0).round() as u32
}

/// Una cantidad de memoria o de disco, como se dice: `512 MB`, `9,8 GB`, `866 GB`, `1,8 TB`.
/// Cuenta de 1024 en 1024, como `df -h` y `free -h`.
pub fn amount(bytes: u64) -> String {
    let (value, unit) = match bytes {
        bytes if bytes >= 1024 * GIB => (bytes as f64 / (1024 * GIB) as f64, "TB"),
        bytes if bytes >= GIB => (bytes as f64 / GIB as f64, "GB"),
        bytes => (bytes as f64 / MIB as f64, "MB"),
    };
    // Con tres cifras ya no hace falta el decimal, y los megas nunca lo llevan.
    if unit == "MB" || value >= 99.95 {
        format!("{value:.0} {unit}")
    } else {
        format!("{value:.1} {unit}").replace('.', ",")
    }
}

/// Una parte de un total: `9,8 de 15,5 GB`, o `512 MB de 15,5 GB` si no se dicen en lo mismo.
pub fn part(used: u64, total: u64) -> String {
    let (used, total) = (amount(used), amount(total));
    match (used.rsplit_once(' '), total.rsplit_once(' ')) {
        (Some((value, unit)), Some((_, same))) if unit == same => format!("{value} de {total}"),
        _ => format!("{used} de {total}"),
    }
}

/// Lo que dice `/proc/meminfo`. Usada es la que no está disponible para un programa nuevo.
pub fn memory(meminfo: &str) -> Option<Memory> {
    let read = |key: &str| {
        let line = meminfo.lines().find(|line| {
            line.strip_prefix(key)
                .is_some_and(|rest| rest.starts_with(':'))
        })?;
        let kib: u64 = line.split_ascii_whitespace().nth(1)?.parse().ok()?;
        Some(kib * KIB)
    };
    let total = read("MemTotal")?;
    let available = read("MemAvailable")?;
    let swap_total = read("SwapTotal").unwrap_or(0);
    let swap_free = read("SwapFree").unwrap_or(0);
    Some(Memory {
        total,
        used: total.saturating_sub(available),
        swap_total,
        swap_used: swap_total.saturating_sub(swap_free),
    })
}

/// Los campos que se le piden a `nvidia-smi`, en este orden, sin cabecera y sin unidades.
pub const NVIDIA_FIELDS: &str = "name,utilization.gpu,memory.used,memory.total,temperature.gpu";

/// Una línea de `nvidia-smi` con [`NVIDIA_FIELDS`]. La memoria viene en MiB.
pub fn nvidia(line: &str) -> Option<Gpu> {
    // El nombre va delante y es lo único que podría llevar una coma.
    let mut fields = line.rsplitn(5, ',').map(str::trim);
    let number = |field: Option<&str>| field?.parse::<f32>().ok().filter(|value| value.is_finite());
    let temperature = number(fields.next());
    let total = number(fields.next());
    let used = number(fields.next());
    let busy = number(fields.next())?;
    let name = fields.next().filter(|name| !name.is_empty())?;
    let mib = |value: f32| (f64::from(value.max(0.0)) * MIB as f64) as u64;
    Some(Gpu {
        name: name.strip_prefix("NVIDIA ").unwrap_or(name).to_string(),
        busy: (busy / 100.0).clamp(0.0, 1.0),
        memory: used.zip(total).map(|(used, total)| (mib(used), mib(total))),
        temperature,
    })
}

/// Las columnas que se le piden a `df`, en este orden y en bytes. El sitio va al final: es lo
/// único que puede llevar espacios.
pub const DF_COLUMNS: &str = "source,fstype,size,used,avail,target";
/// Lo que no es un disco de datos aunque esté en uno: imágenes de solo lectura.
const IMAGES: [&str; 4] = ["squashfs", "iso9660", "udf", "erofs"];
/// Particiones del arranque: no es ahí donde se le acaba el sitio a nadie.
const BOOT: [&str; 2] = ["/boot", "/efi"];

/// Lo que dice `df` con [`DF_COLUMNS`]: los discos de verdad, cada uno una vez, con dónde está
/// montado y de qué dispositivo es.
pub fn disks(df: &str) -> Vec<(String, Disk)> {
    let mut disks: Vec<(String, Disk)> = Vec::new();
    for line in df.lines().skip(1) {
        let mut fields = line.split_ascii_whitespace();
        let (Some(source), Some(kind)) = (fields.next(), fields.next()) else {
            continue;
        };
        let mut number = || fields.next().and_then(|field| field.parse::<u64>().ok());
        let (Some(total), Some(used), Some(free)) = (number(), number(), number()) else {
            continue;
        };
        let mount = fields.collect::<Vec<_>>().join(" ");
        let boot = BOOT
            .iter()
            .any(|boot| mount == *boot || mount.starts_with(&format!("{boot}/")));
        // Un mismo dispositivo montado en varios sitios (subvolúmenes) cuenta una vez.
        let seen = disks.iter().any(|(known, _)| known == source);
        if !source.starts_with("/dev/")
            || IMAGES.contains(&kind)
            || mount.is_empty()
            || total == 0
            || boot
            || seen
        {
            continue;
        }
        disks.push((
            source.to_string(),
            Disk {
                mount,
                total,
                used,
                free,
                solid: None,
            },
        ));
    }
    disks
}

/// Cuál de `mounts` contiene a `path`: el más hondo de los que lo contienen.
pub fn holding<'a>(mounts: impl IntoIterator<Item = &'a str>, path: &str) -> Option<usize> {
    mounts
        .into_iter()
        .enumerate()
        .filter(|(_, mount)| {
            let mount = mount.trim_end_matches('/');
            path.strip_prefix(mount)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
        .max_by_key(|(_, mount)| mount.len())
        .map(|(index, _)| index)
}

/// Lo que la barra dice de cada cosa: su nombre corto y su tanto por ciento.
pub fn readouts(vitals: &Vitals) -> Vec<(&'static str, u32)> {
    let cpu = vitals.cpu.as_ref().map(|cpu| ("CPU", cpu.busy));
    let memory = vitals.memory.map(|memory| ("RAM", memory.share()));
    let gpu = vitals.gpu.as_ref().map(|gpu| ("GPU", gpu.busy));
    let disk = vitals.disks.first().map(|disk| (disk.kind(), disk.share()));
    [cpu, memory, gpu, disk]
        .into_iter()
        .flatten()
        .map(|(name, share)| (name, percent(share)))
        .collect()
}
