use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

use super::*;

#[test]
fn the_volume_and_the_mute_are_read_from_wpctl() {
    assert_eq!(
        parse_volume("Volume: 0.50\n"),
        Some(Sound {
            level: Level::new(0.5),
            muted: false
        })
    );
    assert_eq!(
        parse_volume("Volume: 0.37 [MUTED]\n"),
        Some(Sound {
            level: Level::new(0.37),
            muted: true
        })
    );
    // Por encima del 100 % se queda en el máximo del deslizador.
    assert_eq!(
        parse_volume("Volume: 1.25").map(|sound| sound.level.get()),
        Some(1.0)
    );
    assert_eq!(parse_volume("Could not connect to PipeWire"), None);
    assert_eq!(parse_volume("Volume: alto"), None);
}

#[test]
fn only_changes_of_a_device_or_of_the_default_one_matter() {
    assert!(concerns_output("Event 'change' on sink #56"));
    assert!(
        concerns_output("Event 'new' on source #57"),
        "un micrófono que se enchufa"
    );
    assert!(concerns_output("Event 'change' on server #4294967295"));
    assert!(concerns_output(""), "tras relanzar pactl hay que releer");
    assert!(!concerns_output("Event 'new' on sink-input #120"));
    assert!(!concerns_output("Event 'new' on source-output #130"));
    assert!(!concerns_output("Event 'change' on client #99"));
}

/// Lo que hace `pactl subscribe`: escribe cada evento en el idioma de la sesión (gettext). Así
/// lo traduce al español el propio PulseAudio.
const LIKE_PACTL: &str = r#"case "${LC_ALL:-${LC_MESSAGES:-$LANG}}" in
es*) echo "Evento 'cambiar' en destino #56" ;;
*) echo "Event 'change' on sink #56" ;;
esac
exec sleep 60"#;

/// Un cambio de volumen hecho fuera de la barra se refleja en ella, esté el sistema en el idioma
/// que esté.
#[test]
fn a_change_of_the_output_is_heard_whatever_the_language_of_the_session() {
    const NAME: &str =
        "infra::sound::tests::a_change_of_the_output_is_heard_whatever_the_language_of_the_session";
    const INSIDE: &str = "LCP_SESION_EN_ESPANOL";
    if std::env::var_os(INSIDE).is_none() {
        // El idioma de la sesión está en el entorno. La prueba corre otra vez en un proceso
        // aparte, con el suyo: así no se lo cambia a las demás, que corren a la vez.
        let again = Command::new(std::env::current_exe().expect("este binario de pruebas"))
            .args(["--exact", NAME, "--nocapture"])
            .env(INSIDE, "1")
            .env("LC_ALL", "es_ES.UTF-8")
            .output()
            .expect("lanzar la prueba");
        let said = String::from_utf8_lossy(&again.stderr);
        assert!(again.status.success(), "{}", said.trim());
        return;
    }
    let (sender, heard) = mpsc::channel();
    // Lo mismo que `WpctlSound::watch`, con un programa que se porta como `pactl`.
    let _watch = process::follow("sh", &["-c", LIKE_PACTL], move |line| {
        let _ = sender.send((line.to_string(), concerns_output(line)));
    })
    .expect("lanzar");
    let (line, matters) = heard
        .recv_timeout(Duration::from_secs(5))
        .expect("la línea del cambio");
    assert!(matters, "no se reconoce «{line}»");
}
