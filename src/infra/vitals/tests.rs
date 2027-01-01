use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use super::*;

const STAT: &str = "\
cpu  1000 0 500 8000 500 0 0 0 0 0
cpu0 600 0 300 3800 300 0 0 0 0 0
cpu1 400 0 200 4200 200 0 0 0 0 0
intr 1 2 3
";
/// Mil tics después: el conjunto trabajó 250.
const STAT_LATER: &str = "\
cpu  1200 0 550 8700 550 0 0 0 0 0
cpu0 760 0 340 4080 320 0 0 0 0 0
cpu1 440 0 210 4620 230 0 0 0 0 0
";
/// Otros mil tics después.
const STAT_LATEST: &str = "\
cpu  1400 0 600 9400 600 0 0 0 0 0
cpu0 920 0 380 4360 340 0 0 0 0 0
cpu1 480 0 220 5040 260 0 0 0 0 0
";
/// Un núcleo con sus dos hilos, como lo cuenta `/proc/cpuinfo`.
const CPUINFO: &str = "\
processor\t: 0
model name\t: Intel(R) Core(TM) i5-10400 CPU @ 2.90GHz
physical id\t: 0
core id\t\t: 0

processor\t: 1
model name\t: Intel(R) Core(TM) i5-10400 CPU @ 2.90GHz
physical id\t: 0
core id\t\t: 0

";
const MEMINFO: &str = "\
MemTotal:       16000000 kB
MemAvailable:    6000000 kB
SwapTotal:       8000000 kB
SwapFree:        6000000 kB
";
/// Hace de `df`: apunta que se le llamó y dice siempre lo mismo.
const DF: &str = r#"#!/bin/sh
[ "$1" = --prueba ] && exit 0
echo x >>"$(dirname "$0")/df.veces"
cat <<'FIN'
Filesystem     Type     1B-blocks        Used       Avail Mounted on
/dev/prueba2   ext4   50000000000 30000000000 17500000000 /
tmpfs          tmpfs      8000000        1000     7999000 /tmp
/dev/prueba3   ext4  900000000000 800000000000 55000000000 /home
/dev/otro1     ext4   10000000000  1000000000  9000000000 /mnt/datos
FIN
exit 1
"#;
/// Hace de `nvidia-smi`: apunta quién es y va diciendo cuánto trabaja la gráfica.
const NVIDIA: &str = r#"#!/bin/sh
[ "$1" = --prueba ] && exit 0
echo $$ >"$(dirname "$0")/nvidia.pid"
while :; do
    echo "Tarjeta de prueba, 37, 2048, 8192, 51.5"
    sleep 0.05
done
"#;

/// Una carpeta vacía para una prueba.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("lcp-vitals-{name}-{}", std::process::id()));
    // Puede quedar de una vez anterior.
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("crear la carpeta");
    folder
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().expect("con carpeta")).expect("crear la carpeta");
    fs::write(path, text).expect("escribir");
}

/// Un programa de mentira, listo para lanzarse.
fn stand_in(folder: &Path, name: &str, script: &str) -> String {
    let path = folder.join(name);
    fs::write(&path, script).expect("escribir el programa");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("hacerlo ejecutable");
    // Mientras otro hilo lanza un proceso, el archivo recién escrito puede seguir abierto en
    // ese proceso y no dejarse ejecutar («text file busy»): se espera a que sí.
    let runs = eventually(|| {
        std::process::Command::new(&path)
            .arg("--prueba")
            .status()
            .is_ok()
    });
    assert!(runs, "{name} no se deja ejecutar");
    path.to_string_lossy().into_owned()
}

/// Espera a que `ready` diga que sí, un par de segundos como mucho.
fn eventually(mut ready: impl FnMut() -> bool) -> bool {
    (0..200).any(|_| {
        ready() || {
            thread::sleep(Duration::from_millis(10));
            false
        }
    })
}

/// Un equipo de mentira en `folder`, sin gráfica y sin `df`.
fn machine(folder: &Path) -> SystemVitals {
    write(&folder.join("proc/stat"), STAT);
    write(&folder.join("proc/meminfo"), MEMINFO);
    SystemVitals::at(
        folder.join("proc"),
        folder.join("sys"),
        Some("/home/alguien".to_string()),
        "/no/existe/df",
        "/no/existe/nvidia-smi",
    )
}

#[test]
fn the_processor_load_is_what_changed_since_the_last_reading() {
    let folder = folder("cpu");
    let vitals = machine(&folder);
    // La primera vez mira dos veces, y entre una y otra aquí no cambia nada.
    let first = vitals.read();
    assert_eq!(first.cpu, None);
    assert_eq!(
        first.memory.map(|memory| (memory.total, memory.used)),
        Some((16_000_000 * 1024, 10_000_000 * 1024))
    );
    assert_eq!((first.gpu, first.disks), (None, Vec::new()));

    write(&folder.join("proc/stat"), STAT_LATER);
    let cpu = vitals.read().cpu.expect("ya hay con qué comparar");
    assert!((cpu.busy - 0.25).abs() < 1e-6, "{}", cpu.busy);
    assert_eq!(cpu.cores.len(), 2);
    // Lo que el equipo no dice de su procesador no se inventa.
    assert_eq!(
        (cpu.model.as_str(), cpu.physical, cpu.temperature),
        ("", None, None)
    );
    // Sin cambios desde la última vez no hay carga que decir.
    assert_eq!(vitals.read().cpu, None);
    fs::remove_dir_all(&folder).expect("limpiar");
}

#[test]
fn the_processor_tells_what_it_is_and_how_hot_it_runs() {
    let folder = folder("procesador");
    let vitals = machine(&folder);
    write(&folder.join("proc/cpuinfo"), CPUINFO);
    // Un sensor que no es del procesador y el suyo, que da la temperatura de un núcleo y la
    // del conjunto.
    write(&folder.join("sys/class/hwmon/hwmon0/name"), "disco\n");
    write(
        &folder.join("sys/class/hwmon/hwmon0/temp1_input"),
        "30000\n",
    );
    let sensor = folder.join("sys/class/hwmon/hwmon1");
    write(&sensor.join("name"), "coretemp\n");
    write(&sensor.join("temp1_label"), "Core 0\n");
    write(&sensor.join("temp1_input"), "61000\n");
    write(&sensor.join("temp2_label"), "Package id 0\n");
    write(&sensor.join("temp2_input"), "54000\n");
    assert_eq!(vitals.read().cpu, None, "aún no hay con qué comparar");

    write(&folder.join("proc/stat"), STAT_LATER);
    let cpu = vitals.read().cpu.expect("ya hay con qué comparar");
    assert_eq!(
        (cpu.model.as_str(), cpu.physical, cpu.temperature),
        ("Core i5-10400", Some(1), Some(54.0))
    );
    assert_eq!(
        cpu.note().as_deref(),
        Some("Core i5-10400 · 1 núcleo, 2 hilos · 54 °C")
    );
    // La temperatura se mira cada vez; qué procesador es, una sola.
    write(&sensor.join("temp2_input"), "58500\n");
    write(&folder.join("proc/cpuinfo"), "");
    write(&folder.join("proc/stat"), STAT_LATEST);
    let cpu = vitals.read().cpu.expect("siguió contando");
    assert_eq!(
        (cpu.model.as_str(), cpu.temperature),
        ("Core i5-10400", Some(58.5))
    );
    fs::remove_dir_all(&folder).expect("limpiar");
}

#[test]
fn a_sensor_without_labels_gives_its_first_reading() {
    let folder = folder("sensor");
    let vitals = machine(&folder);
    let sensor = folder.join("sys/class/hwmon/hwmon2");
    write(&sensor.join("name"), "k10temp\n");
    write(&sensor.join("temp1_input"), "47250\n");
    assert_eq!(vitals.read().cpu, None);
    write(&folder.join("proc/stat"), STAT_LATER);
    let cpu = vitals.read().cpu.expect("ya hay con qué comparar");
    assert_eq!(cpu.temperature, Some(47.25));
    // Sin `/proc/cpuinfo`, de qué procesador es no se sabe nada.
    assert_eq!((cpu.model.as_str(), cpu.physical), ("", None));
    fs::remove_dir_all(&folder).expect("limpiar");
}

#[test]
fn a_machine_that_says_nothing_gives_empty_vitals() {
    let folder = folder("nada");
    let vitals = SystemVitals::at(
        folder.join("proc"),
        folder.join("sys"),
        None,
        "/no/existe/df",
        "/no/existe/nvidia-smi",
    );
    assert_eq!(vitals.read(), Vitals::default());
    vitals.rest();
    assert_eq!(vitals.read(), Vitals::default());
    fs::remove_dir_all(&folder).expect("limpiar");
}

#[test]
fn the_disks_come_from_df_with_the_users_one_first_and_are_not_asked_every_time() {
    let folder = folder("discos");
    let df = stand_in(&folder, "df", DF);
    // El disco de /home es de estado sólido y lo dice él; el de / es una partición de uno que
    // gira; del tercero no se sabe.
    write(
        &folder.join("sys/class/block/prueba3/queue/rotational"),
        "0\n",
    );
    write(&folder.join("sys/devices/disco/queue/rotational"), "1\n");
    fs::create_dir_all(folder.join("sys/devices/disco/prueba2")).expect("crear la partición");
    std::os::unix::fs::symlink(
        folder.join("sys/devices/disco/prueba2"),
        folder.join("sys/class/block/prueba2"),
    )
    .expect("enlazar la partición");
    let vitals = SystemVitals::at(
        folder.join("proc"),
        folder.join("sys"),
        Some("/home/alguien".to_string()),
        &df,
        "/no/existe/nvidia-smi",
    );
    let disks = vitals.read().disks;
    let told: Vec<(&str, Option<bool>)> = disks
        .iter()
        .map(|disk| (disk.mount.as_str(), disk.solid))
        .collect();
    assert_eq!(
        told,
        [
            ("/home", Some(true)),
            ("/", Some(false)),
            ("/mnt/datos", None)
        ],
        "aunque df acabe diciendo que falló, lo que escribió vale"
    );
    assert_eq!(disks[0].kind(), "SSD");
    assert_eq!(vitals::percent(disks[0].share()), 94);

    let asked = || {
        fs::read_to_string(folder.join("df.veces"))
            .map(|times| times.lines().count())
            .unwrap_or(0)
    };
    let before = asked();
    assert_eq!(vitals.read().disks, disks);
    assert_eq!(vitals.read().disks, disks);
    assert_eq!(asked(), before, "los discos no se miran en cada lectura");
    fs::remove_dir_all(&folder).expect("limpiar");
}

#[test]
fn an_nvidia_card_is_followed_while_someone_looks_and_let_go_after() {
    let folder = folder("nvidia");
    let nvidia = stand_in(&folder, "nvidia-smi", NVIDIA);
    let vitals = SystemVitals::at(
        folder.join("proc"),
        folder.join("sys"),
        None,
        "/no/existe/df",
        &nvidia,
    );
    let mut gpu = None;
    assert!(
        eventually(|| {
            gpu = vitals.read().gpu;
            gpu.is_some()
        }),
        "la gráfica no dijo nada"
    );
    let gpu = gpu.expect("se acaba de comprobar");
    assert_eq!(gpu.name, "Tarjeta de prueba");
    assert!((gpu.busy - 0.37).abs() < 1e-6);
    assert_eq!(gpu.temperature, Some(51.5));
    let pid: i32 = fs::read_to_string(folder.join("nvidia.pid"))
        .expect("el programa apuntó quién es")
        .trim()
        .parse()
        .expect("un número");
    let alive = || Path::new(&format!("/proc/{pid}")).exists();
    assert!(alive(), "sigue contando mientras se le mira");

    vitals.rest();
    assert!(eventually(|| !alive()), "al dejar de mirar, se para");
    fs::remove_dir_all(&folder).expect("limpiar");
}

#[test]
fn a_card_that_tells_its_load_in_sys_is_read_from_there() {
    let folder = folder("sysfs");
    let device = folder.join("sys/class/drm/card1/device");
    write(&device.join("gpu_busy_percent"), "42\n");
    write(&device.join("mem_info_vram_used"), "1073741824\n");
    write(&device.join("mem_info_vram_total"), "8589934592\n");
    write(&device.join("hwmon/hwmon3/temp1_input"), "61000\n");
    // Una salida de la tarjeta y una tarjeta que no dice nada no cuentan.
    write(
        &folder.join("sys/class/drm/card1-DP-1/device/gpu_busy_percent"),
        "99\n",
    );
    fs::create_dir_all(folder.join("sys/class/drm/card0/device")).expect("crear la tarjeta");
    let vitals = machine(&folder);
    let gpu = vitals.read().gpu.expect("la dice /sys");
    assert_eq!(gpu.name, "");
    assert!((gpu.busy - 0.42).abs() < 1e-6);
    assert_eq!(gpu.memory, Some((1 << 30, 8 << 30)));
    assert_eq!(gpu.temperature, Some(61.0));
    fs::remove_dir_all(&folder).expect("limpiar");
}

#[test]
fn a_program_that_keeps_closing_without_a_word_is_given_up() {
    let mut told = Told::default();
    told.hear("Tarjeta, 5, 1, 2, 40");
    assert!(told.gpu.is_some() && !told.is_hopeless());
    // Se cierra y se le relanza: la primera vez puede ser un tropiezo.
    told.hear("");
    assert_eq!(told.gpu, None);
    told.hear("");
    assert!(!told.is_hopeless());
    // Si vuelve a decir algo, se empieza a contar de nuevo.
    told.hear("Tarjeta, 5, 1, 2, 40");
    told.hear("");
    told.hear("no hay controlador");
    told.hear("");
    assert!(!told.is_hopeless());
    told.hear("");
    assert!(told.is_hopeless());
}
