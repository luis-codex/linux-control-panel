use super::*;

const STAT: &str = "\
cpu  1000 0 500 8000 500 0 0 0 0 0
cpu0 600 0 300 3800 300 0 0 0 0 0
cpu1 400 0 200 4200 200 0 0 0 0 0
intr 12345 0 0
ctxt 999
";

#[test]
fn the_processor_counters_are_the_whole_and_then_each_core() {
    assert_eq!(
        ticks(STAT),
        [
            Ticks {
                busy: 1500,
                total: 10_000
            },
            Ticks {
                busy: 900,
                total: 5000
            },
            Ticks {
                busy: 600,
                total: 5000
            },
        ]
    );
    assert_eq!(ticks(""), []);
    assert_eq!(ticks("cpu  uno dos tres\n"), [], "lo que no son números");
    assert_eq!(ticks("cpu  1 2 3\n"), [], "faltan contadores");
}

#[test]
fn the_processor_load_is_what_it_worked_between_two_readings() {
    let before = ticks(STAT);
    // En 1000 tics más, el conjunto trabajó 250; el primer núcleo 200 de 500 y el otro 50.
    let now = ticks(
        "cpu  1200 0 550 8700 550 0 0 0 0 0\n\
         cpu0 760 0 340 4080 320 0 0 0 0 0\n\
         cpu1 440 0 210 4620 230 0 0 0 0 0\n",
    );
    let load = cpu(&before, &now).expect("hay con qué comparar");
    assert!((load.busy - 0.25).abs() < 1e-6, "{}", load.busy);
    assert_eq!(load.cores.len(), 2);
    assert!((load.cores[0] - 0.4).abs() < 1e-6 && (load.cores[1] - 0.1).abs() < 1e-6);

    assert_eq!(cpu(&[], &now), None, "la primera lectura no tiene anterior");
    assert_eq!(cpu(&now, &now), None, "no pasó tiempo");
    assert_eq!(cpu(&before[..2], &now), None, "cambió el número de núcleos");
    // Un contador que va hacia atrás no da una carga negativa ni mayor que todo.
    let odd = cpu(&now, &before);
    assert_eq!(odd, None);
}

#[test]
fn a_core_that_counted_nothing_is_idle() {
    let before = ticks(STAT);
    let now = ticks(
        "cpu  1100 0 500 8400 500 0 0 0 0 0\n\
         cpu0 700 0 300 4200 300 0 0 0 0 0\n\
         cpu1 400 0 200 4200 200 0 0 0 0 0\n",
    );
    let load = cpu(&before, &now).expect("hay con qué comparar");
    assert_eq!(load.cores[1], 0.0);
    assert!(load.cores[0] > 0.0);
}

#[test]
fn used_memory_is_what_a_new_program_could_not_get() {
    let meminfo = "\
MemTotal:       16000000 kB
MemFree:          500000 kB
MemAvailable:    6000000 kB
SwapCached:        10000 kB
SwapTotal:       8000000 kB
SwapFree:        6000000 kB
";
    let memory = memory(meminfo).expect("se lee");
    assert_eq!(memory.total, 16_000_000 * 1024);
    assert_eq!(memory.used, 10_000_000 * 1024);
    assert_eq!(
        (memory.swap_total, memory.swap_used),
        (8_000_000 * 1024, 2_000_000 * 1024)
    );
    assert_eq!(percent(memory.share()), 63);
    // Sin intercambio también vale; sin lo esencial, no.
    let bare = super::memory("MemTotal: 100 kB\nMemAvailable: 25 kB\n").expect("se lee");
    assert_eq!((bare.swap_total, bare.swap_used), (0, 0));
    assert_eq!(super::memory("MemTotal: 100 kB\n"), None);
    assert_eq!(
        super::memory("MemTotalidad: 1 kB\nMemAvailable: 1 kB\n"),
        None
    );
}

#[test]
fn a_graphics_card_line_gives_its_load_memory_and_temperature() {
    let gpu = nvidia("NVIDIA GeForce RTX 4060, 37, 2048, 8192, 51.5").expect("se lee");
    assert_eq!(gpu.name, "GeForce RTX 4060");
    assert!((gpu.busy - 0.37).abs() < 1e-6);
    assert_eq!(gpu.memory, Some((2048 * 1024 * 1024, 8192 * 1024 * 1024)));
    assert_eq!(gpu.temperature, Some(51.5));

    // Lo que una gráfica no sabe decir falta, pero el resto vale.
    let partial = nvidia("Tarjeta, de prueba, 5, [N/A], [N/A], [N/A]").expect("se lee");
    assert_eq!(partial.name, "Tarjeta, de prueba");
    assert_eq!((partial.memory, partial.temperature), (None, None));
    // Sin saber cuánto trabaja no hay nada que enseñar.
    assert_eq!(nvidia("Tarjeta, [N/A], 1, 2, 3"), None);
    assert_eq!(nvidia(""), None);
    assert_eq!(nvidia("solo un nombre"), None);
    assert_eq!(
        nvidia("Tarjeta, 250, 1, 2, 3").map(|gpu| gpu.busy),
        Some(1.0)
    );
}

const DF: &str = "\
Filesystem     Type     1B-blocks        Used       Avail Mounted on
dev            devtmpfs   8000000           0     8000000 /dev
/dev/sda2      ext4   50000000000 30000000000 17500000000 /
tmpfs          tmpfs      8000000        1000     7999000 /tmp
/dev/sda2      ext4   50000000000 30000000000 17500000000 /var/lib/cosas
/dev/sdb1      ext4  900000000000 800000000000 55000000000 /home
/dev/sda1      vfat    1000000000   400000000   600000000 /boot
/dev/sdc1      vfat    1000000000   400000000   600000000 /efi/EFI
/dev/loop3     squashfs 100000000   100000000           0 /var/lib/imagen
/dev/sdd1      exfat  64000000000  1000000000 63000000000 /run/media/alguien/Mi disco
/dev/sde1      ext4             0           0           0 /mnt/vacio
linea rota
";

#[test]
fn only_real_disks_are_listed_and_each_one_once() {
    let disks = disks(DF);
    let told: Vec<(&str, &str)> = disks
        .iter()
        .map(|(source, disk)| (source.as_str(), disk.mount.as_str()))
        .collect();
    assert_eq!(
        told,
        [
            ("/dev/sda2", "/"),
            ("/dev/sdb1", "/home"),
            ("/dev/sdd1", "/run/media/alguien/Mi disco"),
        ]
    );
    let home = &disks[1].1;
    assert_eq!(
        (home.total, home.used, home.free),
        (900_000_000_000, 800_000_000_000, 55_000_000_000)
    );
    // Lleno es lo usado frente a lo que el usuario puede usar, como lo cuenta df.
    assert_eq!(percent(home.share()), 94);
    assert_eq!(super::disks(""), []);
}

#[test]
fn the_disk_of_a_folder_is_the_deepest_mount_that_holds_it() {
    let mounts = ["/", "/home", "/home/alguien/datos", "/hom"];
    let at = |path: &str| holding(mounts, path).map(|index| mounts[index]);
    assert_eq!(at("/home/alguien"), Some("/home"));
    assert_eq!(at("/home/alguien/datos/fotos"), Some("/home/alguien/datos"));
    assert_eq!(at("/home"), Some("/home"));
    assert_eq!(
        at("/homer"),
        Some("/"),
        "un nombre parecido no es estar dentro"
    );
    assert_eq!(at("/var/log"), Some("/"));
    assert_eq!(holding(["/mnt/a"], "/home/alguien"), None);
}

#[test]
fn amounts_read_like_the_system_tools_tell_them() {
    const GB: u64 = 1024 * 1024 * 1024;
    assert_eq!(amount(0), "0 MB");
    assert_eq!(amount(512 * 1024 * 1024), "512 MB");
    assert_eq!(amount(GB), "1,0 GB");
    assert_eq!(amount(GB * 98 / 10), "9,8 GB");
    assert_eq!(amount(GB * 999 / 10), "99,9 GB");
    assert_eq!(
        amount(GB * 9996 / 100),
        "100 GB",
        "lo que redondea a tres cifras no lleva decimal"
    );
    assert_eq!(amount(866 * GB), "866 GB");
    assert_eq!(amount(1024 * GB), "1,0 TB");
    assert_eq!(amount(1843 * GB), "1,8 TB");
}

#[test]
fn percentages_stay_between_nothing_and_everything() {
    assert_eq!(percent(0.0), 0);
    assert_eq!(percent(0.124), 12);
    assert_eq!(percent(0.995), 100);
    assert_eq!(percent(7.0), 100);
    assert_eq!(percent(-1.0), 0);
    assert_eq!(percent(f32::NAN), 0);
}

#[test]
fn the_bar_tells_only_what_could_be_read() {
    let disk = |solid| Disk {
        mount: "/".to_string(),
        total: 100,
        used: 45,
        free: 45,
        solid,
    };
    let all = Vitals {
        cpu: Some(Cpu {
            busy: 0.12,
            cores: vec![0.2, 0.04],
            ..Cpu::default()
        }),
        memory: Some(Memory {
            total: 100,
            used: 63,
            ..Memory::default()
        }),
        gpu: Some(Gpu {
            busy: 0.08,
            ..Gpu::default()
        }),
        disks: vec![disk(Some(true)), disk(Some(false))],
    };
    assert_eq!(
        readouts(&all),
        [("CPU", 12), ("RAM", 63), ("GPU", 8), ("SSD", 50)]
    );
    // Sin gráfica que lo diga, y con un disco del que no se sabe de qué es.
    let some = Vitals {
        gpu: None,
        cpu: None,
        disks: vec![disk(None)],
        ..all
    };
    assert_eq!(readouts(&some), [("RAM", 63), ("DISCO", 50)]);
    assert_eq!(disk(Some(false)).kind(), "HDD");
    assert_eq!(readouts(&Vitals::default()), []);
}

#[test]
fn a_part_of_a_total_says_the_unit_once_when_it_is_the_same() {
    const GB: u64 = 1024 * 1024 * 1024;
    assert_eq!(part(10 * GB, 16 * GB), "10,0 de 16,0 GB");
    assert_eq!(part(GB / 2, 16 * GB), "512 MB de 16,0 GB");
    assert_eq!(part(0, 0), "0 de 0 MB");
}

#[test]
fn the_notes_tell_what_is_known_and_nothing_else() {
    const GB: u64 = 1024 * 1024 * 1024;
    let memory = Memory {
        total: 16 * GB,
        used: 10 * GB,
        swap_total: 8 * GB,
        swap_used: 3 * GB / 2,
    };
    assert_eq!(memory.note(), "10,0 de 16,0 GB · intercambio 1,5 de 8,0 GB");
    let bare = Memory {
        swap_total: 0,
        swap_used: 0,
        ..memory
    };
    assert_eq!(bare.note(), "10,0 de 16,0 GB");

    let gpu = Gpu {
        name: "GeForce RTX 4060".to_string(),
        busy: 0.08,
        memory: Some((3 * GB / 2, 8 * GB)),
        temperature: Some(45.6),
    };
    assert_eq!(
        gpu.note().as_deref(),
        Some("GeForce RTX 4060 · 46 °C · vídeo 1,5 de 8,0 GB")
    );
    assert_eq!(gpu.memory_share().map(percent), Some(19));
    let quiet = Gpu {
        name: String::new(),
        memory: None,
        temperature: None,
        ..gpu.clone()
    };
    assert_eq!((quiet.note(), quiet.memory_share()), (None, None));
    let unnamed = Gpu {
        name: String::new(),
        ..gpu
    };
    assert_eq!(
        unnamed.note().as_deref(),
        Some("46 °C · vídeo 1,5 de 8,0 GB")
    );

    let disk = Disk {
        mount: "/home".to_string(),
        total: 500 * GB,
        used: 238 * GB,
        free: 238 * GB,
        solid: Some(true),
    };
    assert_eq!(disk.note(), "238 de 500 GB · quedan 238 GB");
}

#[test]
fn many_cores_share_a_bar_and_few_keep_their_own() {
    let cores = [0.2, 0.4, 0.6, 0.8, 1.0];
    assert_eq!(bars(&cores, 8), cores);
    assert_eq!(bars(&cores, 5), cores);
    // De dos en dos: el que queda suelto va solo.
    let paired = bars(&cores, 3);
    assert_eq!(paired.len(), 3);
    assert!((paired[0] - 0.3).abs() < 1e-6 && (paired[1] - 0.7).abs() < 1e-6);
    assert_eq!(paired[2], 1.0);
    assert_eq!(bars(&[0.5; 256], 64).len(), 64);
    assert_eq!(bars(&[], 64), [] as [f32; 0]);
    assert_eq!(
        bars(&cores, 0).len(),
        1,
        "sin sitio para ninguna, una con todos"
    );
}
