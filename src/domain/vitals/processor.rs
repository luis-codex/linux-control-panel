//! El procesador: cuánto trabaja, qué procesador es y a qué temperatura está. Aquí se entiende
//! lo que dicen de él `/proc/stat`, `/proc/cpuinfo` y su sensor.

use std::collections::BTreeSet;

use super::{percent, share};

#[cfg(test)]
mod tests;

/// El procesador: cuánto trabaja en conjunto y cada hilo, de 0 a 1, y lo que se sepa de él.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cpu {
    pub busy: f32,
    /// Cuánto trabaja cada hilo, que es lo que cuenta el sistema: un núcleo con dos hilos son
    /// dos.
    pub cores: Vec<f32>,
    /// Qué procesador es. Vacío: no lo dice.
    pub model: String,
    /// Cuántos núcleos tiene. `None`: no lo dice.
    pub physical: Option<usize>,
    /// En grados Celsius.
    pub temperature: Option<f32>,
}

impl Cpu {
    /// Este mismo, con lo que sus contadores no dicen: qué procesador es y su temperatura.
    pub fn known_as(self, chip: &Chip, temperature: Option<f32>) -> Self {
        Self {
            model: chip.model.clone(),
            physical: chip.cores,
            temperature,
            ..self
        }
    }

    /// Cuánto trabaja el hilo que más trabaja.
    pub fn busiest(&self) -> Option<f32> {
        self.cores.iter().copied().reduce(f32::max)
    }

    /// Lo mismo, como se dice junto a las barras de los hilos.
    pub fn busiest_note(&self) -> Option<String> {
        self.busiest()
            .map(|busy| format!("el más activo, {} %", percent(busy)))
    }

    /// Qué es cada barra cuando sus hilos se pintan en `bars` barras.
    pub fn breakdown(&self, bars: usize) -> String {
        let threads = self.cores.len();
        if bars > 0 && bars < threads {
            return format!("Cada barra, {} hilos", threads.div_ceil(bars));
        }
        // Sin hilos de más, cada hilo es un núcleo.
        if self.physical == Some(threads) {
            "Por núcleo".to_string()
        } else {
            "Por hilo".to_string()
        }
    }

    /// Qué procesador es, cuántos núcleos e hilos tiene y a qué temperatura está: lo que se
    /// sepa.
    pub fn note(&self) -> Option<String> {
        let model = (!self.model.is_empty()).then(|| self.model.clone());
        let threads = self.cores.len();
        let count = match self.physical {
            Some(cores) if threads > 0 && cores != threads => Some(format!(
                "{}, {}",
                counted(cores, "núcleo"),
                counted(threads, "hilo")
            )),
            Some(cores) => Some(counted(cores, "núcleo")),
            None if threads > 0 => Some(counted(threads, "hilo")),
            None => None,
        };
        let temperature = self.temperature.map(|degrees| format!("{degrees:.0} °C"));
        let known: Vec<String> = [model, count, temperature].into_iter().flatten().collect();
        (!known.is_empty()).then(|| known.join(" · "))
    }
}

/// `count` cosas de las que una es `one`: `1 hilo`, `16 hilos`.
fn counted(count: usize, one: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {one}s")
    }
}

/// Lo que no cambia de un procesador: qué modelo es y cuántos núcleos tiene.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chip {
    /// Vacío: no lo dice.
    pub model: String,
    /// `None`: no lo dice.
    pub cores: Option<usize>,
}

/// Lo que dice `/proc/cpuinfo`: un bloque por hilo, con el modelo y con el núcleo y el zócalo
/// en los que está.
pub fn chip(cpuinfo: &str) -> Chip {
    let value = |block: &str, key: &str| {
        block.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            (name.trim() == key).then(|| value.trim().to_string())
        })
    };
    let threads: Vec<&str> = cpuinfo
        .split("\n\n")
        .filter(|block| value(block, "processor").is_some())
        .collect();
    let model = threads
        .iter()
        .find_map(|block| value(block, "model name"))
        .map(|raw| model(&raw))
        .unwrap_or_default();
    // Dos hilos del mismo núcleo dicen el mismo zócalo y el mismo núcleo. Si alguno no lo dice,
    // no se pueden contar.
    let seats: Option<BTreeSet<(String, String)>> = threads
        .iter()
        .map(|block| Some((value(block, "physical id")?, value(block, "core id")?)))
        .collect();
    Chip {
        model,
        cores: seats.map(|seats| seats.len()).filter(|count| *count > 0),
    }
}

/// Palabras del nombre de un procesador que no dicen cuál es.
const NOISE: [&str; 5] = ["Intel", "AMD", "CPU", "Processor", "Gen"];
/// Las marcas registradas que lleva pegadas.
const MARKS: [&str; 4] = ["(R)", "(r)", "(TM)", "(tm)"];

/// El nombre de un procesador como se dice: sin el fabricante, las marcas, la frecuencia ni
/// cuántos núcleos tiene, que se cuenta aparte.
pub fn model(raw: &str) -> String {
    let plain = MARKS
        .iter()
        .fold(raw.to_string(), |name, mark| name.replace(mark, ""));
    // Detrás de la arroba va la frecuencia; detrás de «with», su gráfica.
    let name = plain.split(" @ ").next().unwrap_or_default();
    let name = name.split(" with ").next().unwrap_or_default();
    let words: Vec<&str> = name
        .split_whitespace()
        .filter(|word| {
            // «13th Gen»: de qué generación es ya lo dice su número.
            let ordinal = word.starts_with(|first: char| first.is_ascii_digit())
                && ["th", "st", "nd", "rd"]
                    .iter()
                    .any(|end| word.ends_with(end));
            !(NOISE.contains(word) || ordinal || word.ends_with("-Core"))
        })
        .collect();
    if words.is_empty() {
        raw.trim().to_string()
    } else {
        words.join(" ")
    }
}

/// Los sensores que dicen la temperatura del procesador, por cómo se llaman en `/sys`: los de
/// Intel, los de AMD y los de las placas ARM.
pub const CPU_SENSORS: [&str; 4] = ["coretemp", "k10temp", "zenpower", "cpu_thermal"];
/// Cómo rotulan esos sensores la temperatura del procesador entero, y no la de un núcleo.
pub const WHOLE_CHIP: [&str; 3] = ["Package id 0", "Tctl", "Tdie"];

/// Una temperatura como la escribe `/sys`, en milésimas de grado.
pub fn degrees(millis: &str) -> Option<f32> {
    let millis: f32 = millis.trim().parse().ok()?;
    millis.is_finite().then_some(millis / 1000.0)
}

/// Los hilos en `most` barras como mucho: si son más, se juntan de dos en dos, de tres en
/// tres…, y cada barra dice la media de los suyos.
pub fn bars(cores: &[f32], most: usize) -> Vec<f32> {
    let group = cores.len().div_ceil(most.max(1)).max(1);
    cores
        .chunks(group)
        .map(|chunk| chunk.iter().sum::<f32>() / chunk.len() as f32)
        .collect()
}

/// Los contadores de un procesador, o de uno de sus hilos, desde que arrancó el equipo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ticks {
    pub busy: u64,
    pub total: u64,
}

/// Lo que dice `/proc/stat` del procesador: los contadores del conjunto y, detrás, los de cada
/// hilo.
pub fn ticks(stat: &str) -> Vec<Ticks> {
    stat.lines()
        .take_while(|line| line.starts_with("cpu"))
        .filter_map(|line| {
            // Usuario, nice, sistema, parado, esperando al disco, interrupciones (dos) y lo
            // que se llevó otra máquina. Lo de después ya va contado en lo anterior.
            let counts: Vec<u64> = line
                .split_ascii_whitespace()
                .skip(1)
                .take(8)
                .map(str::parse)
                .collect::<Result<_, _>>()
                .ok()?;
            let idle = counts.get(3)? + counts.get(4)?;
            let total: u64 = counts.iter().sum();
            Some(Ticks {
                busy: total - idle,
                total,
            })
        })
        .collect()
}

/// Cuánto trabajó el procesador entre dos lecturas de sus contadores. `None`: no hay con qué
/// comparar, o entre una y otra no pasó tiempo. Qué procesador es no lo dicen: ver
/// [`Cpu::known_as`].
pub fn cpu(before: &[Ticks], now: &[Ticks]) -> Option<Cpu> {
    let busy = |before: &Ticks, now: &Ticks| {
        let total = now
            .total
            .checked_sub(before.total)
            .filter(|total| *total > 0)?;
        Some(share(now.busy.saturating_sub(before.busy), total))
    };
    // Si cambió el número de hilos, los de antes ya no son los mismos.
    if before.len() != now.len() {
        return None;
    }
    let (whole_before, cores_before) = before.split_first()?;
    let (whole, cores) = now.split_first()?;
    Some(Cpu {
        busy: busy(whole_before, whole)?,
        // Un hilo parado del todo puede no haber contado nada.
        cores: cores_before
            .iter()
            .zip(cores)
            .map(|(before, now)| busy(before, now).unwrap_or(0.0))
            .collect(),
        ..Cpu::default()
    })
}
