use super::*;

/// Dos núcleos con dos hilos cada uno, como los cuenta `/proc/cpuinfo`: los hilos 0 y 2 van en
/// un núcleo y los 1 y 3, en el otro.
const CPUINFO: &str = "\
processor\t: 0
vendor_id\t: GenuineIntel
model name\t: Intel(R) Core(TM) i5-10400 CPU @ 2.90GHz
physical id\t: 0
siblings\t: 4
core id\t\t: 0
cpu cores\t: 2

processor\t: 1
model name\t: Intel(R) Core(TM) i5-10400 CPU @ 2.90GHz
physical id\t: 0
core id\t\t: 1

processor\t: 2
model name\t: Intel(R) Core(TM) i5-10400 CPU @ 2.90GHz
physical id\t: 0
core id\t\t: 0

processor\t: 3
model name\t: Intel(R) Core(TM) i5-10400 CPU @ 2.90GHz
physical id\t: 0
core id\t\t: 1

";

#[test]
fn the_chip_is_its_model_and_its_cores_counted_once() {
    assert_eq!(
        chip(CPUINFO),
        Chip {
            model: "Core i5-10400".to_string(),
            cores: Some(2)
        }
    );
    // El mismo número de núcleo en otro zócalo es otro núcleo.
    let twin = CPUINFO.replacen(
        "physical id\t: 0\ncore id\t\t: 1",
        "physical id\t: 1\ncore id\t\t: 1",
        1,
    );
    assert_eq!(chip(&twin).cores, Some(3));
    // Una placa ARM no dice así su modelo, ni en qué núcleo va cada hilo.
    let arm = "processor\t: 0\nBogoMIPS\t: 108.00\n\nprocessor\t: 1\nBogoMIPS\t: 108.00\n\n\
               Hardware\t: Placa de prueba\n";
    assert_eq!(chip(arm), Chip::default());
    assert_eq!(chip(""), Chip::default());
}

#[test]
fn a_model_is_told_without_the_maker_the_marks_and_the_frequency() {
    for (raw, told) in [
        ("Intel(R) Core(TM) i5-10400 CPU @ 2.90GHz", "Core i5-10400"),
        ("13th Gen Intel(R) Core(TM) i5-13400F", "Core i5-13400F"),
        ("Intel(R) Core(TM) Ultra 7 155H", "Core Ultra 7 155H"),
        (
            "Intel(R) Xeon(R) CPU E5-2680 v4 @ 2.40GHz",
            "Xeon E5-2680 v4",
        ),
        ("AMD Ryzen 7 5800X 8-Core Processor", "Ryzen 7 5800X"),
        (
            "AMD Ryzen 5 PRO 4650G with Radeon Graphics",
            "Ryzen 5 PRO 4650G",
        ),
        ("AMD FX(tm)-8350 Eight-Core Processor", "FX-8350"),
        ("  Procesador de prueba  ", "Procesador de prueba"),
    ] {
        assert_eq!(model(raw), told, "{raw}");
    }
    // Si no queda nada que decir, lo que venía.
    assert_eq!(model("Intel(R) CPU"), "Intel(R) CPU");
    assert_eq!(model(""), "");
}

#[test]
fn the_note_tells_what_is_known_of_the_processor() {
    let cpu = Cpu {
        busy: 0.12,
        cores: vec![0.1; 16],
        model: "Ryzen 7 5700X".to_string(),
        physical: Some(8),
        temperature: Some(53.6),
    };
    assert_eq!(
        cpu.note().as_deref(),
        Some("Ryzen 7 5700X · 8 núcleos, 16 hilos · 54 °C")
    );
    // Sin hilos de más, solo los núcleos.
    let plain = Cpu {
        physical: Some(16),
        ..cpu.clone()
    };
    assert_eq!(
        plain.note().as_deref(),
        Some("Ryzen 7 5700X · 16 núcleos · 54 °C")
    );
    // Si no dice cuántos núcleos tiene, los hilos que cuenta el sistema.
    let bare = Cpu {
        model: String::new(),
        physical: None,
        temperature: None,
        ..cpu
    };
    assert_eq!(bare.note().as_deref(), Some("16 hilos"));
    let single = Cpu {
        cores: vec![0.5],
        physical: Some(1),
        ..bare.clone()
    };
    assert_eq!(single.note().as_deref(), Some("1 núcleo"));
    let lone = Cpu {
        cores: vec![0.5],
        ..bare
    };
    assert_eq!(lone.note().as_deref(), Some("1 hilo"));
    assert_eq!(Cpu::default().note(), None);
}

#[test]
fn the_bars_of_the_threads_say_what_each_one_is() {
    let cpu = Cpu {
        cores: vec![0.31, 0.08, 0.14, 0.05],
        physical: Some(2),
        ..Cpu::default()
    };
    assert_eq!(cpu.breakdown(4), "Por hilo");
    assert_eq!(cpu.busiest_note().as_deref(), Some("el más activo, 31 %"));
    let plain = Cpu {
        physical: Some(4),
        ..cpu.clone()
    };
    assert_eq!(plain.breakdown(4), "Por núcleo");
    let unknown = Cpu {
        physical: None,
        ..cpu
    };
    assert_eq!(unknown.breakdown(4), "Por hilo");
    // Con más hilos que barras, cada barra junta varios.
    let many = Cpu {
        cores: vec![0.1; 128],
        ..Cpu::default()
    };
    assert_eq!(
        many.breakdown(bars(&many.cores, 64).len()),
        "Cada barra, 2 hilos"
    );
    let none = Cpu::default();
    assert_eq!((none.busiest(), none.busiest_note()), (None, None));
}

#[test]
fn what_the_counters_do_not_say_comes_from_the_chip_and_its_sensor() {
    let load = Cpu {
        busy: 0.25,
        cores: vec![0.4, 0.1],
        ..Cpu::default()
    };
    let chip = Chip {
        model: "Core i5-10400".to_string(),
        cores: Some(1),
    };
    assert_eq!(
        load.clone().known_as(&chip, Some(47.0)),
        Cpu {
            model: "Core i5-10400".to_string(),
            physical: Some(1),
            temperature: Some(47.0),
            ..load
        }
    );
}

#[test]
fn a_sensor_tells_thousandths_of_a_degree() {
    assert_eq!(degrees("54000\n"), Some(54.0));
    assert_eq!(degrees("36500"), Some(36.5));
    assert_eq!(degrees(""), None);
    assert_eq!(degrees("caliente"), None);
    assert_eq!(degrees("NaN"), None);
}
