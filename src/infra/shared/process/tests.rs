use std::sync::mpsc;

use super::*;

const SOON: Duration = Duration::from_secs(5);

#[test]
fn a_program_gives_back_what_it_wrote() {
    assert_eq!(
        run("printf", &["hola %s", "mundo"]).expect("printf"),
        "hola mundo"
    );
}

#[test]
fn a_missing_program_is_told_apart_from_one_that_fails() {
    assert_eq!(
        run("no-existe-este-programa", &[]),
        Err(ServiceError::Missing("no-existe-este-programa".to_string()))
    );
    let error = run("sh", &["-c", "echo mal >&2; exit 3"]).expect_err("sale con error");
    assert_eq!(
        error,
        ServiceError::Failed {
            command: "sh -c echo mal >&2; exit 3".to_string(),
            detail: "mal".to_string(),
        }
    );
}

#[test]
fn a_program_that_never_answers_is_not_waited_for() {
    let asked = Instant::now();
    let answer = answered("sleep", &["30"], Some(Duration::from_millis(150)));
    assert_eq!(
        answer,
        Err(ServiceError::Failed {
            command: "sleep 30".to_string(),
            detail: "no contestó en 150ms".to_string(),
        })
    );
    assert!(asked.elapsed() < SOON, "tardó {:?}", asked.elapsed());
    // Al que sí acaba, aunque se tome su tiempo, se le espera si se pide.
    assert_eq!(
        patient("sh", &["-c", "sleep 0.3; printf listo"]).expect("sh"),
        "listo"
    );
}

/// Hay programas que dicen cosas con el código con el que salen: ese código no se juzga aquí.
#[test]
fn a_program_can_be_asked_how_it_ended_instead_of_only_whether_it_went_well() {
    let ended = outcome("sh", &["-c", "echo dicho; echo queja >&2; exit 3"], SOON).expect("sh");
    assert_eq!(ended.status.code(), Some(3));
    assert_eq!(
        (ended.stdout, ended.stderr),
        (b"dicho\n".to_vec(), b"queja\n".to_vec())
    );
    assert_eq!(
        refusal(
            "sh",
            &["-c", "x"],
            &outcome("sh", &["-c", "echo queja >&2; exit 3"], SOON).expect("sh")
        ),
        ServiceError::Failed {
            command: "sh -c x".to_string(),
            detail: "queja".to_string(),
        }
    );
    // Si calló, se dice con qué salió; y el que no existe o no contesta falla como siempre.
    let quiet = outcome("sh", &["-c", "exit 3"], SOON).expect("sh");
    assert!(matches!(
        refusal("sh", &[], &quiet),
        ServiceError::Failed { detail, .. } if detail.contains('3')
    ));
    assert_eq!(
        outcome("no-existe-este-programa", &[], SOON).map(|_| ()),
        Err(ServiceError::Missing("no-existe-este-programa".to_string()))
    );
    let late = outcome("sleep", &["30"], Duration::from_millis(150));
    assert!(matches!(
        late,
        Err(ServiceError::Failed { detail, .. }) if detail == "no contestó en 150ms"
    ));
}

/// El que deja otro programa en marcha le deja también sus tubos: escuchándolos, parecería que
/// no ha acabado hasta que acabe el otro.
#[test]
fn a_program_that_leaves_another_running_is_not_waited_past_its_own_end() {
    const LEAVES_ONE: &str = "sleep 3 & exit 0";
    let asked = Instant::now();
    assert_eq!(settled("sh", &["-c", LEAVES_ONE], SOON), Ok(()));
    assert!(
        asked.elapsed() < Duration::from_secs(2),
        "esperó al que quedaba en marcha: {:?}",
        asked.elapsed()
    );
    // Cómo acabó sí cuenta, y el que no acaba a tiempo no se espera.
    assert!(matches!(
        settled("sh", &["-c", "exit 3"], SOON),
        Err(ServiceError::Failed { detail, .. }) if detail.contains('3')
    ));
    assert_eq!(
        settled("no-existe-este-programa", &[], SOON),
        Err(ServiceError::Missing("no-existe-este-programa".to_string()))
    );
    assert!(matches!(
        settled("sleep", &["30"], Duration::from_millis(150)),
        Err(ServiceError::Failed { detail, .. }) if detail == "no contestó en 150ms"
    ));
}

#[test]
fn what_a_program_writes_is_read_whole_however_much_it_is() {
    // Más de lo que cabe en un tubo, por los dos a la vez: si no se leyeran según llega, el
    // programa se quedaría esperando a que alguien le hiciera sitio.
    const BOTH: &str = "head -c 300000 /dev/zero | tr '\\0' a; head -c 300000 /dev/zero >&2";
    let written = output("sh", &["-c", BOTH]).expect("sh");
    assert_eq!(written.len(), 300_000);
    assert!(written.iter().all(|byte| *byte == b'a'));
    // Y lo que dijo al fallar se sigue contando, acabe por donde acabe.
    assert_eq!(
        said("sh", &["-c", "echo a medias; exit 1"]).expect("sh"),
        "a medias\n"
    );
    assert!(said("sh", &["-c", "exit 1"]).is_err());
}

#[test]
fn a_followed_program_writes_the_same_whatever_the_language_of_the_session() {
    let (sender, lines) = mpsc::channel();
    let _watch = follow(
        "sh",
        &["-c", "echo \"$LC_ALL\"; exec sleep 60"],
        move |line| {
            let _ = sender.send(line.to_string());
        },
    )
    .expect("lanzar");
    assert_eq!(lines.recv_timeout(SOON).expect("su configuración"), "C");
}

#[test]
fn a_program_is_found_in_the_path_or_by_its_own_path() {
    let shell = find_program("sh").expect("sh está en PATH");
    assert!(shell.is_absolute());
    assert_eq!(find_program(&shell.to_string_lossy()), Some(shell));
    assert_eq!(find_program("no-existe-este-programa"), None);
    assert_eq!(find_program("/no/existe"), None);
}

#[test]
fn following_a_program_delivers_its_lines_until_the_watch_is_dropped() {
    let (sender, lines) = mpsc::channel();
    let watch = follow(
        "sh",
        &["-c", "echo uno; echo dos; exec sleep 60"],
        move |line| {
            let _ = sender.send(line.to_string());
        },
    )
    .expect("lanzar");
    assert_eq!(lines.recv_timeout(SOON).expect("primera línea"), "uno");
    assert_eq!(lines.recv_timeout(SOON).expect("segunda línea"), "dos");
    drop(watch);
    // Al soltarla se mata el programa: el hilo acaba y suelta su extremo del canal.
    assert_eq!(
        lines.recv_timeout(SOON),
        Err(mpsc::RecvTimeoutError::Disconnected)
    );
}

#[test]
fn following_a_missing_program_says_which_one_is_missing() {
    let watch = follow("no-existe-este-programa", &[], |_| {});
    assert!(matches!(
        watch,
        Err(ServiceError::Missing(program)) if program == "no-existe-este-programa"
    ));
}

#[test]
fn a_file_can_be_fed_to_a_program() {
    let input = std::env::temp_dir().join(format!("lcp-feed-{}", std::process::id()));
    std::fs::write(&input, "tres palabras aquí").expect("escribir");
    assert_eq!(feed("grep", &["-q", "palabras"], &input), Ok(()));
    assert!(feed("grep", &["-q", "ausente"], &input).is_err());
    std::fs::remove_file(input).expect("limpiar");
}
