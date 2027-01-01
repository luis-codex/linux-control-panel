use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Instant;

use super::*;

/// Hace de Hex en marcha y sin nada entre manos. Apunta, junto a él, con qué se le llama.
const RUNNING: &str = r#"#!/bin/sh
[ $# -eq 0 ] && exit 0
echo "$*" >>"$0.pedido"
[ "$1" = status ] && cat "$0.estado"
exit 0
"#;
/// Instalado y sin arrancar: lo dice y sale con su código.
const STOPPED: &str = r#"#!/bin/sh
[ $# -eq 0 ] && exit 0
echo "Hex is not running" >&2
exit 3
"#;
/// Uno que se niega a todo.
const REFUSES: &str = r#"#!/bin/sh
[ $# -eq 0 ] && exit 0
echo "meetings are disabled" >&2
exit 1
"#;
/// Uno que contesta bien a todo, y tarde.
const SLOW_ONE: &str = r#"#!/bin/sh
[ $# -eq 0 ] && exit 0
sleep 0.4
[ "$1" = status ] && echo '{}'
exit 0
"#;
/// Uno que, al arrancarlo, deja la aplicación en marcha con lo que él tenía abierto.
const LEAVES_THE_APP: &str = r#"#!/bin/sh
[ $# -eq 0 ] && exit 0
sleep 3 &
exit 0
"#;
const SOON: Duration = Duration::from_secs(2);

/// Una carpeta vacía para una prueba.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("lcp-hex-{name}-{}", std::process::id()));
    // Puede quedar de una vez anterior que no acabó.
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("crear la carpeta");
    folder
}

/// Un Hex de mentira en `folder`, listo para lanzarse.
fn stand_in(folder: &Path, script: &str) -> String {
    let path = folder.join("hex");
    fs::write(&path, script).expect("escribir el Hex de mentira");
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
    assert!(runs, "el Hex de mentira no se deja lanzar");
    path.to_string_lossy().into_owned()
}

/// La voz por el Hex de mentira `program`, con los plazos de verdad.
fn voice(program: &str) -> HexVoice {
    HexVoice {
        program: program.to_string(),
        ..HexVoice::new()
    }
}

/// Lo que escribe `hex status --json`: lo que aquí se usa y algo de lo que no.
fn status(capture: &str, meeting: &str, meetings: bool) -> String {
    format!(
        r#"{{"version":6,"status":"status","pid":4242,
            "capture":{{"state":"{capture}","recording":null,"pending_jobs":0}},
            "meeting":{{"state":"{meeting}","id":null,"title":null,"elapsed_seconds":61.2}},
            "features":{{"meetings":{meetings},"history_retention":"week"}},
            "labs":[],"update":"current"}}"#
    )
}

fn failed(command: String, detail: &str) -> ServiceError {
    ServiceError::Failed {
        command,
        detail: detail.to_string(),
    }
}

#[test]
fn what_hex_says_of_itself_is_what_its_controls_show() {
    let read = |capture, meeting, meetings| {
        parse(status(capture, meeting, meetings).as_bytes()).expect("se entiende")
    };
    assert_eq!(read("idle", "idle", true), Voice::IDLE);
    let dictations = [
        ("idle", Dictation::Idle),
        ("recording", Dictation::Listening),
        ("transcribing", Dictation::Transcribing),
        ("unknown", Dictation::Unknown),
        ("otra-cosa", Dictation::Unknown),
    ];
    for (said, dictation) in dictations {
        assert_eq!(read(said, "idle", true).dictation(), dictation, "{said}");
    }
    let meetings = [
        ("idle", Meeting::Idle),
        // Arrancando ya cuenta como grabando, y parando ya no.
        ("starting", Meeting::Recording),
        ("recording", Meeting::Recording),
        ("stopping", Meeting::Transcribing),
        ("transcribing", Meeting::Transcribing),
        ("otra-cosa", Meeting::Unavailable),
    ];
    for (said, meeting) in meetings {
        assert_eq!(read("idle", said, true).meeting(), meeting, "{said}");
    }
    // Con las reuniones sin activar no hay reunión que valga, diga lo que diga su estado.
    let off = read("recording", "idle", false);
    assert_eq!(
        (off.dictation(), off.meeting()),
        (Dictation::Listening, Meeting::Unavailable)
    );
}

#[test]
fn what_is_missing_is_taken_as_not_said_and_what_is_not_a_status_is_not_understood() {
    assert_eq!(
        parse(b"{}"),
        Some(Voice::Running {
            dictation: Dictation::Unknown,
            meeting: Meeting::Unavailable,
        })
    );
    // Una versión que calla sobre si las reuniones están activadas.
    assert_eq!(
        parse(br#"{"capture":{"state":"idle"},"meeting":{"state":"idle"}}"#),
        Some(Voice::IDLE)
    );
    for nonsense in ["", "hola", "[]", "3", r#"{"capture":"idle"}"#] {
        assert_eq!(parse(nonsense.as_bytes()), None, "{nonsense}");
    }
}

#[test]
fn a_running_hex_is_asked_for_its_status_and_nothing_else() {
    let folder = folder("en-marcha");
    let program = stand_in(&folder, RUNNING);
    fs::write(
        format!("{program}.estado"),
        status("recording", "recording", true),
    )
    .expect("escribir su estado");
    assert_eq!(
        voice(&program).read(),
        Ok(Voice::Running {
            dictation: Dictation::Listening,
            meeting: Meeting::Recording,
        })
    );
    let asked = fs::read_to_string(format!("{program}.pedido")).expect("lo que se le pidió");
    assert_eq!(asked, "status --json\n", "preguntar no le pide nada más");
    fs::remove_dir_all(&folder).expect("limpiar");
}

#[test]
fn each_request_is_one_order_to_hex() {
    let folder = folder("ordenes");
    let program = stand_in(&folder, RUNNING);
    let voice = voice(&program);
    let requests = [
        Request::Start,
        Request::ToggleDictation,
        Request::RecordMeeting,
        Request::StopMeeting,
    ];
    for request in requests {
        assert_eq!(voice.ask(request), Ok(()), "{request:?}");
    }
    let asked = fs::read_to_string(format!("{program}.pedido")).expect("lo que se le pidió");
    assert_eq!(
        asked,
        "start\ndictation toggle\nmeetings record\nmeetings stop\n"
    );
    fs::remove_dir_all(&folder).expect("limpiar");
}

#[test]
fn without_hex_installed_there_is_no_voice_and_that_is_not_a_failure() {
    let folder = folder("sin-instalar");
    let program = folder.join("hex").to_string_lossy().into_owned();
    let voice = voice(&program);
    assert_eq!(voice.read(), Ok(Voice::Missing));
    // Pedirle algo sí falla, y dice qué falta.
    for request in [Request::Start, Request::ToggleDictation] {
        assert_eq!(
            voice.ask(request),
            Err(ServiceError::Missing(program.clone())),
            "{request:?}"
        );
    }
    fs::remove_dir_all(&folder).expect("limpiar");
}

#[test]
fn a_hex_that_is_not_running_says_so_with_its_exit_code() {
    let folder = folder("apagado");
    let program = stand_in(&folder, STOPPED);
    let voice = voice(&program);
    assert_eq!(voice.read(), Ok(Voice::Stopped));
    // Apagado no dicta: la orden falla con lo que él dice.
    assert_eq!(
        voice.ask(Request::ToggleDictation),
        Err(failed(
            format!("{program} dictation toggle"),
            "Hex is not running"
        ))
    );
    fs::remove_dir_all(&folder).expect("limpiar");
}

#[test]
fn a_hex_that_fails_or_answers_nonsense_is_an_error() {
    let folder = folder("fallo");
    let program = stand_in(&folder, REFUSES);
    let voice = voice(&program);
    assert_eq!(
        voice.read(),
        Err(failed(
            format!("{program} status --json"),
            "meetings are disabled"
        ))
    );
    assert_eq!(
        voice.ask(Request::RecordMeeting),
        Err(failed(
            format!("{program} meetings record"),
            "meetings are disabled"
        ))
    );
    // Arrancarlo no escucha lo que diga: cuenta con qué salió.
    assert!(matches!(
        voice.ask(Request::Start),
        Err(ServiceError::Failed { command, detail })
            if command == format!("{program} start") && detail.contains('1')
    ));
    // Y uno que sale bien sin decir cómo está tampoco vale.
    let program = stand_in(&folder, RUNNING);
    fs::write(format!("{program}.estado"), "  no soy json  ").expect("escribir su estado");
    assert_eq!(
        self::voice(&program).read(),
        Err(ServiceError::Unreadable {
            command: format!("{program} status --json"),
            text: "no soy json".to_string(),
        })
    );
    fs::remove_dir_all(&folder).expect("limpiar");
}

/// Empezar y cerrar una reunión pueden tardar 8 s, y arrancar Hex también lo suyo: a eso se le
/// espera más. A lo demás no, que la barra pregunta cada dos segundos.
#[test]
fn only_what_takes_long_is_given_longer() {
    let folder = folder("plazos");
    let program = stand_in(&folder, SLOW_ONE);
    let voice = HexVoice {
        program: program.clone(),
        prompt: Duration::from_millis(100),
        slow: Duration::from_secs(20),
    };
    for request in [Request::Start, Request::RecordMeeting, Request::StopMeeting] {
        assert_eq!(voice.ask(request), Ok(()), "{request:?}");
    }
    let late = "no contestó en 100ms";
    assert_eq!(
        voice.ask(Request::ToggleDictation),
        Err(failed(format!("{program} dictation toggle"), late))
    );
    assert_eq!(
        voice.read(),
        Err(failed(format!("{program} status --json"), late))
    );
    // Los plazos de verdad: el de siempre, y uno que cubre de sobra esos 8 s.
    let real = HexVoice::new();
    assert_eq!((real.program.as_str(), real.prompt), ("hex", PROMPT));
    assert!(real.slow >= Duration::from_secs(12) && real.slow > real.prompt);
    fs::remove_dir_all(&folder).expect("limpiar");
}

#[test]
fn starting_hex_does_not_wait_for_the_app_it_leaves_running() {
    let folder = folder("arranque");
    let program = stand_in(&folder, LEAVES_THE_APP);
    let asked = Instant::now();
    assert_eq!(voice(&program).ask(Request::Start), Ok(()));
    assert!(
        asked.elapsed() < SOON,
        "esperó a la aplicación: {:?}",
        asked.elapsed()
    );
    fs::remove_dir_all(&folder).expect("limpiar");
}
