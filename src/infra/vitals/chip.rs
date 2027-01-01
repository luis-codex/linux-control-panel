//! Lo que los contadores del procesador no dicen: qué modelo es, que lo cuenta `/proc/cpuinfo`,
//! y a qué temperatura está, que la da su sensor en `/sys`.

use std::fs;
use std::path::{Path, PathBuf};

use crate::domain::vitals::{self, CPU_SENSORS, Chip, WHOLE_CHIP};

/// Qué procesador es. Si `/proc/cpuinfo` no se deja leer, uno del que no se sabe nada.
pub(super) fn chip(proc: &Path) -> Chip {
    fs::read_to_string(proc.join("cpuinfo"))
        .map(|cpuinfo| vitals::chip(&cpuinfo))
        .unwrap_or_default()
}

/// El archivo de `/sys` que dice la temperatura del procesador, si hay un sensor suyo.
pub(super) fn sensor(sys: &Path) -> Option<PathBuf> {
    let mut sensors = listed(&sys.join("class/hwmon"));
    sensors.sort();
    sensors.into_iter().find_map(|sensor| {
        let name = fs::read_to_string(sensor.join("name")).ok()?;
        if !CPU_SENSORS.contains(&name.trim()) {
            return None;
        }
        // Un sensor da varias temperaturas: vale la del procesador entero, si la rotula; si no,
        // la primera.
        let mut labels = listed(&sensor);
        labels.sort();
        let whole = labels.into_iter().find_map(|label| {
            let reading = label.file_name()?.to_str()?.strip_suffix("_label")?;
            let text = fs::read_to_string(&label).ok()?;
            (reading.starts_with("temp") && WHOLE_CHIP.contains(&text.trim()))
                .then(|| sensor.join(format!("{reading}_input")))
        });
        whole
            .or_else(|| Some(sensor.join("temp1_input")))
            .filter(|input| input.is_file())
    })
}

/// Lo que dice ahora ese archivo, en grados.
pub(super) fn temperature(input: &Path) -> Option<f32> {
    vitals::degrees(&fs::read_to_string(input).ok()?)
}

/// Lo que hay en una carpeta. Si no se deja leer, nada.
fn listed(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .collect()
        })
        .unwrap_or_default()
}
