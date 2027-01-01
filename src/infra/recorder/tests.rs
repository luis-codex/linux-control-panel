use std::os::unix::fs::PermissionsExt;

use super::*;
use crate::domain::clock::Moment;
use crate::domain::recording::Fps;

struct Noon;
impl ClockPort for Noon {
    fn now(&self) -> Moment {
        Moment {
            year: 2026,
            month: 3,
            day: 14,
            weekday: 5,
            hour: 12,
            minute: 0,
            second: 0,
        }
    }
}

/// Hace de grabador: no graba nada. Como el de verdad, sigue en marcha hasta que le llega
/// SIGINT, y entonces deja su «vídeo». Al arrancar apunta, junto a él, con qué se le llamó. Un shell no puede atender una señal que heredó
/// ignorada, y eso pasa al lanzar las pruebas en segundo plano: `env` se la devuelve.
const RECORDS: &str = r#"#!/usr/bin/env -S --default-signal=INT sh
[ $# -eq 0 ] && exit 0
asked="$*"
out=
while [ $# -gt 0 ]; do
    [ "$1" = -o ] && out=$2
    shift
done
printf '%s' "$asked" >"$out.pedido"
trap 'printf video >"$out"; exit 0' INT
while :; do sleep 0.02; done
"#;
/// Uno que no puede grabar: lo dice y se cierra.
const REFUSES: &str = r#"#!/bin/sh
[ $# -eq 0 ] && exit 0
echo "gsr info: probando" >&2
echo "gsr error: no hay con qué capturar" >&2
echo "update fps: 0" >&2
exit 1
"#;
/// Uno que arranca bien y al poco se cierra solo, como al llenarse el disco.
const GIVES_UP: &str = r#"#!/bin/sh
[ $# -eq 0 ] && exit 0
sleep 0.8
echo "gsr error: no queda sitio" >&2
exit 1
"#;
/// Con qué se le dice, al proceso que muere grabando, qué programa usar y dónde guardar.
const PROGRAM_VAR: &str = "LCP_PRUEBA_GRABADOR";
const FOLDER_VAR: &str = "LCP_PRUEBA_CARPETA";
/// Con qué sale ese proceso: ni el de unas pruebas que pasan ni el de unas que fallan.
const DIED_RECORDING: i32 = 42;

/// Lo que el grabador ha ido contando.
type Told = Arc<Mutex<Vec<(String, String)>>>;

/// Una carpeta vacía para una prueba.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("lcp-grabador-{name}-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("crear la carpeta");
    folder
}

/// Un grabador de mentira, listo para lanzarse.
fn stand_in(folder: &Path, script: &str) -> String {
    let path = folder.join("grabador");
    fs::write(&path, script).expect("escribir el grabador");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("hacerlo ejecutable");
    // Mientras otro hilo lanza un proceso, el archivo recién escrito puede seguir abierto en
    // ese proceso y no dejarse ejecutar («text file busy»): se espera a que sí.
    let runs = (0..200).any(|_| {
        let ran = Command::new(&path)
            .status()
            .is_ok_and(|status| status.success());
        if !ran {
            thread::sleep(Duration::from_millis(10));
        }
        ran
    });
    assert!(runs, "el grabador de mentira no se deja lanzar");
    path.to_string_lossy().into_owned()
}

/// Un grabador que usa `program` y guarda en `folder`, y lo que vaya contando. No avisa por
/// el escritorio de quien lanza las pruebas.
fn recorder(program: &str, folder: &Path) -> (GsrRecorder, Told) {
    let told = Told::default();
    let recorder = GsrRecorder {
        program: program.to_string(),
        folder: folder.join("videos"),
        log: folder.join("grabador.log"),
        clock: Arc::new(Noon),
        available: process::find_program(program).is_some(),
        announce: Arc::new({
            let told = told.clone();
            move |summary, body| locked(&told).push((summary.to_string(), body.to_string()))
        }),
        starting: Mutex::new(()),
        run: Mutex::new(None),
    };
    (recorder, told)
}

fn told(told: &Told) -> Vec<(String, String)> {
    locked(told).clone()
}

fn asked(region: Option<&str>, how: Recording) -> String {
    arguments(region, how, "/videos/a.mp4").join(" ")
}

#[test]
fn the_whole_screen_is_recorded_unless_a_region_is_given() {
    let how = Recording::default();
    assert_eq!(
        asked(None, how),
        "-w screen -f 60 -q very_high -a default_output -o /videos/a.mp4"
    );
    assert_eq!(
        asked(Some("640x480+10+20"), how),
        "-w region -region 640x480+10+20 -f 60 -q very_high -a default_output -o /videos/a.mp4"
    );
}

/// Cada ajuste llega al grabador con su nombre, como los pide su manual.
#[test]
fn what_the_user_chose_is_what_the_recorder_is_asked() {
    let with = |system_audio, microphone| Recording {
        system_audio,
        microphone,
        ..Recording::default()
    };
    // Sin sonido no se le nombra ninguna fuente.
    assert_eq!(
        asked(None, with(false, false)),
        "-w screen -f 60 -q very_high -o /videos/a.mp4"
    );
    assert!(asked(None, with(false, true)).contains(" -a default_input "));
    // Los dos, en una sola pista.
    let both = arguments(None, with(true, true), "/videos/a.mp4");
    let source = both
        .iter()
        .position(|word| word == "-a")
        .expect("con sonido");
    assert_eq!(both[source + 1], "default_output|default_input");
    assert_eq!(both.iter().filter(|word| *word == "-a").count(), 1);

    let presets = Quality::ALL.map(|quality| {
        let how = Recording {
            quality,
            fps: Fps::from(30),
            ..Recording::default()
        };
        let words = arguments(None, how, "/videos/a.mp4");
        assert!(words.windows(2).any(|pair| pair == ["-f", "30"]));
        let at = words.iter().position(|word| word == "-q").expect("calidad");
        words[at + 1].clone()
    });
    assert_eq!(presets, ["medium", "high", "very_high", "ultra"]);
}

/// Sin nada en marcha, parar no hace nada ni avisa de nada.
#[test]
fn stopping_when_nothing_is_recording_does_nothing() {
    let folder = folder("nada");
    let (recorder, said) = recorder("true", &folder);
    assert!(!recorder.is_recording());
    assert_eq!(recorder.stop(), Ok(None));
    assert_eq!(told(&said), []);
    fs::remove_dir_all(folder).expect("limpiar");
}

/// Un proceso de verdad, que no graba nada: arranca, sigue hasta que se le para y deja su vídeo.
#[test]
fn a_recording_runs_until_it_is_stopped_and_leaves_its_video() {
    let folder = folder("parar");
    let (recorder, said) = recorder(&stand_in(&folder, RECORDS), &folder);
    assert!(recorder.is_available());
    assert_eq!(recorder.elapsed(), None, "aún no graba");
    let chosen = Recording {
        quality: Quality::Ultra,
        fps: Fps::from(30),
        system_audio: true,
        microphone: true,
    };
    assert_eq!(recorder.start(false, chosen), Ok(true));
    assert!(recorder.is_recording());
    // Empezar otra vez no lanza un segundo grabador.
    assert_eq!(recorder.start(false, Recording::default()), Ok(true));
    assert_eq!(told(&said), []);

    let name = format!("{}.mp4", Noon.now().stamp());
    let video = folder.join("videos").join(&name);
    // Al grabador le llegó lo que se eligió, no lo de fábrica.
    assert_eq!(
        fs::read_to_string(video.with_extension("mp4.pedido")).ok(),
        Some(format!(
            "-w screen -f 30 -q ultra -a default_output|default_input -o {}",
            video.display()
        ))
    );
    // Lo que lleva grabando crece, y empezó a contar al arrancar.
    let first = recorder.elapsed().expect("graba");
    thread::sleep(Duration::from_millis(30));
    let later = recorder.elapsed().expect("sigue grabando");
    assert!(later >= first + Duration::from_millis(30) && later < Duration::from_secs(20));

    assert_eq!(recorder.stop(), Ok(Some(video.clone())));
    assert_eq!(fs::read_to_string(&video).ok().as_deref(), Some("video"));
    assert!(!recorder.is_recording());
    assert_eq!(recorder.elapsed(), None);
    assert_eq!(told(&said), [(SAVED.to_string(), name)]);
    assert_eq!(recorder.stop(), Ok(None));
    assert_eq!(told(&said).len(), 1);
    fs::remove_dir_all(folder).expect("limpiar");
}

/// El grabador se cierra enseguida si no puede grabar: se cuenta por qué, con sus palabras, y
/// no queda nada en marcha.
#[test]
fn a_recorder_that_cannot_record_says_why() {
    let folder = folder("fallar");
    let (refuses, said) = recorder(&stand_in(&folder, REFUSES), &folder);
    let why = "gsr error: no hay con qué capturar".to_string();
    assert!(matches!(
        refuses.start(false, Recording::default()),
        Err(ServiceError::Failed { detail, .. }) if detail == why
    ));
    assert!(!refuses.is_recording());
    assert_eq!(told(&said), [(CANNOT_RECORD.to_string(), why)]);

    // Uno que se cierra sin decir nada.
    let (silent, said) = recorder("false", &folder);
    assert!(matches!(
        silent.start(false, Recording::default()),
        Err(ServiceError::Failed { command, .. }) if command == "false"
    ));
    assert_eq!(
        told(&said),
        [(
            CANNOT_RECORD.to_string(),
            "se cerró nada más arrancar".to_string()
        )]
    );

    let (missing, _) = recorder("no-existe-este-programa", &folder);
    assert!(!missing.is_available());
    assert_eq!(
        missing.start(false, Recording::default()),
        Err(ServiceError::Missing("no-existe-este-programa".to_string()))
    );
    fs::remove_dir_all(folder).expect("limpiar");
}

/// Una grabación que se para sin que nadie se lo pida no se queda como si siguiera: se cuenta.
#[test]
fn a_recording_that_stops_on_its_own_is_told() {
    let folder = folder("sola");
    let (recorder, said) = recorder(&stand_in(&folder, GIVES_UP), &folder);
    assert_eq!(recorder.start(false, Recording::default()), Ok(true));
    assert!(recorder.is_recording());
    let stopped = (0..300).any(|_| {
        thread::sleep(Duration::from_millis(10));
        !told(&said).is_empty()
    });
    assert!(stopped, "nadie contó que la grabación se paró");
    assert_eq!(
        told(&said),
        [(
            STOPPED_ALONE.to_string(),
            "gsr error: no queda sitio".to_string()
        )]
    );
    assert!(!recorder.is_recording());
    assert_eq!(recorder.stop(), Ok(None));
    assert_eq!(told(&said).len(), 1);
    fs::remove_dir_all(folder).expect("limpiar");
}

/// No es una prueba: es el proceso que la de abajo deja morir mientras graba, sin deshacer
/// nada, como si lo mataran.
#[test]
#[ignore = "solo la lanza a_recorder_left_behind_closes_its_video"]
fn dies_while_recording() {
    let (Some(program), Some(folder)) =
        (std::env::var_os(PROGRAM_VAR), std::env::var_os(FOLDER_VAR))
    else {
        return;
    };
    let (recorder, _) = recorder(&program.to_string_lossy(), Path::new(&folder));
    let code = match recorder.start(false, Recording::default()) {
        Ok(true) => DIED_RECORDING,
        _ => 1,
    };
    std::process::exit(code);
}

/// Si la barra muere sin llegar a parar al grabador, el núcleo le manda la misma señal: el
/// vídeo se cierra en vez de seguir grabándose sin nadie que lo pare.
#[test]
fn a_recorder_left_behind_closes_its_video() {
    if process::find_program(LEASH[0]).is_none() {
        return;
    }
    let folder = folder("morir");
    let status = Command::new(std::env::current_exe().expect("este programa"))
        .args([
            "--exact",
            "infra::recorder::tests::dies_while_recording",
            "--ignored",
        ])
        .env(PROGRAM_VAR, stand_in(&folder, RECORDS))
        .env(FOLDER_VAR, &folder)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("lanzar el proceso que muere");
    assert_eq!(status.code(), Some(DIED_RECORDING), "no llegó a grabar");

    let video = folder
        .join("videos")
        .join(format!("{}.mp4", Noon.now().stamp()));
    let closed = (0..300).any(|_| {
        thread::sleep(Duration::from_millis(10));
        video.is_file()
    });
    assert!(closed, "el grabador siguió en marcha sin su dueño");
    fs::remove_dir_all(folder).expect("limpiar");
}
