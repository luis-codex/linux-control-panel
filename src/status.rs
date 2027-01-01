//! `linux-control-panel status`: lo que la barra lee del sistema, en texto. No cambia nada.

use std::fmt::Write as _;

use linux_control_panel::domain::detail::Detail;
use linux_control_panel::domain::launcher::Hit;
use linux_control_panel::domain::notifications::Row;
use linux_control_panel::domain::radio::Radio;
use linux_control_panel::domain::theme::Appearance;
use linux_control_panel::domain::vitals::{History, readouts};
use linux_control_panel::domain::voice::{Kind, Voice};
use linux_control_panel::ui::shell::{Hold, Panel, Services, Shell, State};

mod pictures;

use pictures::pictures;

/// Lee todos los servicios y cuenta qué contestó cada uno.
pub fn report(services: &Services) -> String {
    let (state, problems) = State::read(services);
    let radio = |radio: &Radio, linked: &str| match radio {
        Radio::Unavailable => "no disponible".to_string(),
        Radio::Off => "apagado".to_string(),
        Radio::On { link: None } => "encendido".to_string(),
        Radio::On { link: Some(name) } => format!("encendido, {linked} «{name}»"),
    };
    let media = match &state.media {
        None => "nada".to_string(),
        Some(track) => format!(
            "«{}» — {} ({}{})",
            track.title,
            track.artist,
            if track.playing { "sonando" } else { "en pausa" },
            if track.artwork.is_some() {
                ", con carátula"
            } else {
                ""
            },
        ),
    };
    let window = match (&state.active_class, state.active_app()) {
        (Some(class), Some(name)) => format!("{class} → se enseña «{name}»"),
        _ => "ninguna".to_string(),
    };
    let with_icon = state
        .apps
        .iter()
        .filter(|app| app.icon_path.is_some())
        .count();
    let system = &state.system;
    let lines = [
        (
            "sistema",
            format!(
                "{}{}; logotipo: {}",
                system.name,
                system
                    .kernel
                    .as_ref()
                    .map(|kernel| format!(", núcleo {kernel}"))
                    .unwrap_or_default(),
                system
                    .logo
                    .as_ref()
                    .map_or("no trae".to_string(), |logo| logo.display().to_string()),
            ),
        ),
        (
            "sonido",
            format!(
                "{} %{}",
                state.sound.level.percent(),
                if state.sound.muted {
                    ", silenciado"
                } else {
                    ""
                }
            ),
        ),
        ("wi-fi", radio(&state.wifi, "conectado a")),
        ("bluetooth", radio(&state.bluetooth, "enlazado con")),
        ("reproducción", media),
        (
            "modo",
            match state.appearance {
                Appearance::Light => "claro".to_string(),
                Appearance::Dark => "oscuro".to_string(),
            },
        ),
        ("ventana activa", window),
        (
            "aplicaciones",
            format!("{} ({with_icon} con icono)", state.apps.len()),
        ),
        (
            "fondo",
            format!(
                "{} × {} px",
                state.wallpaper.width(),
                state.wallpaper.height()
            ),
        ),
        (
            "espacios",
            match state.workspaces.list() {
                [] => "no se sabe".to_string(),
                list => format!(
                    "{}; en pantalla, {}",
                    list.len(),
                    state
                        .workspaces
                        .active()
                        .map_or("uno sin número".to_string(), |id| format!("el {id}")),
                ),
            },
        ),
        ("miniaturas", pictures(services, &state)),
        ("voz", voice(services)),
        ("hora", state.moment.label()),
        (
            "tema",
            format!(
                "{}, barra {}",
                state.settings.theme.label(),
                state.settings.menu_bar.label().to_lowercase()
            ),
        ),
    ];
    let mut report = String::new();
    for (name, value) in lines {
        // Escribir en un String no falla.
        let _ = writeln!(report, "{name:<16}{value}");
    }
    if problems.is_empty() {
        report.push_str("\ntodos los servicios contestaron\n");
    } else {
        report.push_str("\nproblemas:\n");
        for problem in problems {
            let _ = writeln!(report, "  - {problem}");
        }
    }
    report
}

/// Cómo está Hex, que dicta y graba las reuniones: se le pregunta, sin pedirle nada.
fn voice(services: &Services) -> String {
    match services.voice.read() {
        Ok(Voice::Missing) => "Hex no está instalado".to_string(),
        Ok(Voice::Stopped) => "Hex está instalado y sin arrancar".to_string(),
        Ok(Voice::Failed) => "Hex no contesta".to_string(),
        Ok(voice @ Voice::Running { .. }) => format!(
            "Hex en marcha; dictado: {}; reunión: {}",
            voice.face(Kind::Dictation).text,
            voice.face(Kind::Meeting).text
        ),
        Err(error) => format!("no: {error}"),
    }
}

/// Cuántas lecturas lleva cada gráfica del monitor. Llenas, cuentan dos minutos.
fn charts(history: &History) -> String {
    let told: Vec<String> = [
        ("cpu", &history.cpu),
        ("memory", &history.memory),
        ("gpu", &history.gpu),
    ]
    .into_iter()
    .filter(|(_, trail)| !trail.is_empty())
    .map(|(name, trail)| format!("{name}:{}", trail.len()))
    .collect();
    if told.is_empty() {
        "none".to_string()
    } else {
        told.join(",")
    }
}

/// `linux-control-panel state`: lo que enseña la barra en marcha, en una línea de `clave=valor`
/// para leerla desde un script.
pub fn running(shell: &Shell) -> String {
    let state = shell.state();
    let panels: Vec<&str> = shell
        .open_panels()
        .iter()
        .map(|panel| match panel {
            Panel::ControlCenter => "control-center",
            Panel::Spotlight => "spotlight",
            Panel::SystemMenu => "system-menu",
            Panel::Workspaces => "workspaces",
            Panel::Notifications => "notifications",
            Panel::Monitor => "monitor",
        })
        .collect();
    let radio = |radio: &Radio| match radio {
        Radio::Unavailable => "unavailable",
        Radio::Off => "off",
        Radio::On { .. } => "on",
    };
    let yes = |value: bool| if value { "yes" } else { "no" };
    let spaces: Vec<String> = state
        .workspaces
        .list()
        .iter()
        .map(|space| space.id.to_string())
        .collect();
    // Del detalle abierto: cuántos renglones enseña y cuáles van encendidos, sin sus nombres.
    let detail = shell.detail();
    let rows: Vec<bool> = detail
        .into_iter()
        .flat_map(|detail| shell.sections(detail))
        .flat_map(|section| section.rows)
        .map(|row| row.lit)
        .collect();
    let lit: Vec<String> = rows
        .iter()
        .enumerate()
        .filter(|(_, lit)| **lit)
        .map(|(index, _)| index.to_string())
        .collect();
    // De los grupos de avisos del centro: cuántos van plegados y cuántos desplegados.
    let center = shell.center_rows();
    let count = |wanted: fn(&Row) -> bool| center.iter().filter(|row| wanted(row)).count();
    let fields = [
        (
            "panels",
            if panels.is_empty() {
                "none".to_string()
            } else {
                panels.join(",")
            },
        ),
        (
            "hold",
            match shell.hold() {
                None => "none",
                Some(Hold::Hover) => "hover",
                Some(Hold::Pinned) => "pinned",
            }
            .to_string(),
        ),
        (
            "space",
            state
                .workspaces
                .active()
                .map_or("none".to_string(), |id| id.to_string()),
        ),
        ("spaces", spaces.join(",")),
        // De la vista de espacios: de cuántas ventanas guarda imagen, sin lo que enseñan.
        ("previews", shell.previews().len().to_string()),
        // Del último movimiento pintado: fotogramas, ms que duró, ms de la peor espera entre
        // dos y ms del que más costó preparar. En una pantalla de 100 Hz lo fluido es una espera
        // de 10; si es mayor y preparar costó poco, el retraso vino de fuera.
        (
            "motion",
            shell.motion().map_or("none".to_string(), |cadence| {
                let ms = |seconds: f32| seconds * 1000.0;
                format!(
                    "{}/{:.0}/{:.0}/{:.1}",
                    cadence.frames,
                    ms(cadence.span),
                    ms(cadence.worst),
                    ms(cadence.busy)
                )
            }),
        ),
        (
            "detail",
            match detail {
                None => "none",
                Some(Detail::Wifi) => "wifi",
                Some(Detail::Bluetooth) => "bluetooth",
                Some(Detail::Sound) => "sound",
                Some(Detail::Capture) => "capture",
            }
            .to_string(),
        ),
        ("rows", rows.len().to_string()),
        (
            "lit",
            if lit.is_empty() {
                "none".to_string()
            } else {
                lit.join(",")
            },
        ),
        // De los avisos: cuántos guarda el centro y cuántos asoman, sin lo que dicen.
        ("notices", state.center.notices().len().to_string()),
        ("banners", state.center.banners().len().to_string()),
        (
            "piles",
            count(|row| matches!(row, Row::Pile(..))).to_string(),
        ),
        (
            "unfolded",
            count(|row| matches!(row, Row::Head(_))).to_string(),
        ),
        ("quiet", yes(state.center.is_quiet()).to_string()),
        ("recording", yes(shell.is_recording()).to_string()),
        // Lo que lleva la grabación, como lo dice la barra, y con qué se graba.
        (
            "timer",
            shell
                .recording_time()
                .map_or_else(|| "none".to_string(), |time| time.to_string()),
        ),
        (
            "quality",
            state.settings.recording.quality.slug().to_string(),
        ),
        ("fps", state.settings.recording.fps.get().to_string()),
        ("audio", state.settings.recording.audio().to_string()),
        // De Hex: si está, y cómo van el dictado y la reunión.
        ("hex", shell.voice().slug().to_string()),
        ("dictation", shell.voice().dictation().slug().to_string()),
        ("meeting", shell.voice().meeting().slug().to_string()),
        // Del monitor del equipo: si la barra lo lleva, lo que dicen sus cifras y la x de su
        // centro, de donde cuelga su pieza.
        ("monitor", yes(shell.shows_monitor()).to_string()),
        (
            "vitals",
            match readouts(shell.vitals()) {
                told if told.is_empty() => "none".to_string(),
                told => told
                    .iter()
                    .map(|(name, percent)| format!("{name}:{percent}"))
                    .collect::<Vec<_>>()
                    .join(","),
            },
        ),
        (
            "spot",
            shell
                .monitor_spot()
                .map_or("none".to_string(), |spot| format!("{spot:.0}")),
        ),
        ("charts", charts(shell.history())),
        ("theme", state.settings.theme.slug().to_string()),
        ("bar", state.settings.menu_bar.slug().to_string()),
        ("mode", state.appearance.slug().to_string()),
        ("wifi", radio(&state.wifi).to_string()),
        ("bluetooth", radio(&state.bluetooth).to_string()),
        ("volume", state.sound.level.percent().to_string()),
        ("muted", yes(state.sound.muted).to_string()),
        ("hud", yes(shell.hud_shown()).to_string()),
        (
            "playing",
            yes(state.media.as_ref().is_some_and(|track| track.playing)).to_string(),
        ),
        ("hits", shell.hits().len().to_string()),
        // El resultado de la cuenta escrita en el buscador, si lo escrito es una cuenta.
        (
            "answer",
            match shell.hits().first() {
                Some(Hit::Answer { result }) => result.clone(),
                _ => "none".to_string(),
            },
        ),
        ("selected", shell.selected().to_string()),
        // Va la última: puede llevar espacios.
        ("query", shell.query().to_string()),
    ];
    fields
        .map(|(name, value)| format!("{name}={value}"))
        .join(" ")
}
