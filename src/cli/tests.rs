use super::*;

fn args(line: &str) -> Result<Args> {
    parse(line.split_whitespace().map(str::to_string))
}

#[test]
fn without_words_it_runs_the_bar() {
    let args = args("").expect("vacío");
    assert_eq!(args.command, Command::Bar);
    assert_eq!(args.size, (1920, 1080));
    assert!(!args.demo && !args.generated);
    assert_eq!((args.wallpaper, args.settings), (None, None));
}

#[test]
fn an_order_and_its_options_come_in_any_order() {
    let args = args("--settings /tmp/s.toml shot /tmp/out --generated --size 1280x800")
        .expect("orden con opciones");
    assert_eq!(args.command, Command::Shot("/tmp/out".into()));
    assert_eq!(args.settings, Some("/tmp/s.toml".into()));
    assert_eq!(args.size, (1280, 800));
    assert!(args.generated);
}

#[test]
fn toggle_names_a_panel_of_the_bar() {
    for (name, panel) in [
        ("control-center", Panel::ControlCenter),
        ("spotlight", Panel::Spotlight),
        ("system-menu", Panel::SystemMenu),
        ("workspaces", Panel::Workspaces),
        ("notifications", Panel::Notifications),
        ("monitor", Panel::Monitor),
    ] {
        let args = args(&format!("toggle {name}")).expect("panel");
        assert_eq!(args.command, Command::Toggle(panel));
    }
    let error = args("toggle dock").expect_err("no existe").to_string();
    assert!(
        error.contains("dock") && error.contains("spotlight"),
        "{error}"
    );
    assert!(args("toggle").is_err(), "falta el panel");
}

#[test]
fn volume_names_a_nudge_to_its_keys() {
    for (way, nudge) in [
        ("up", Nudge::Up),
        ("down", Nudge::Down),
        ("mute", Nudge::Mute),
    ] {
        let args = args(&format!("volume {way}")).expect("toque");
        assert_eq!(args.command, Command::Volume(nudge));
    }
    let error = args("volume louder").expect_err("no existe").to_string();
    assert!(
        error.contains("louder") && error.contains("mute"),
        "{error}"
    );
    assert!(args("volume").is_err(), "falta hacia dónde");
}

#[test]
fn the_demo_bar_and_the_wallpaper_are_options_of_the_bar() {
    let args = args("--demo --wallpaper /tmp/fondo.png").expect("barra de mentira");
    assert_eq!(args.command, Command::Bar);
    assert!(args.demo);
    assert_eq!(args.wallpaper, Some("/tmp/fondo.png".into()));
}

/// Para probar los avisos sin quitárselos a quien los atienda en la sesión.
#[test]
fn the_bus_of_the_notifications_can_be_another_one() {
    assert_eq!(args("").expect("vacío").bus, None, "el de la sesión");
    let args = args("--demo --bus unix:path=/tmp/bus").expect("otro bus");
    assert_eq!(args.bus.as_deref(), Some("unix:path=/tmp/bus"));
    assert!(args.demo);
}

#[test]
fn what_it_does_not_understand_is_an_error_that_shows_the_usage() {
    for line in [
        "--color rojo",
        "status quit",
        "--size 10x10",
        "--size grande",
        "--wallpaper",
        "--bus",
    ] {
        let error = args(line).expect_err(line).to_string();
        assert!(!error.is_empty());
    }
    let error = args("bailar").expect_err("no es una orden").to_string();
    assert!(
        error.contains("«bailar»") && error.contains("uso:"),
        "{error}"
    );
    assert_eq!(args("--help").expect("ayuda").command, Command::Help);
}

#[test]
fn the_version_can_be_asked_as_an_order_or_as_an_option() {
    for line in ["version", "--version", "-V"] {
        assert_eq!(args(line).expect(line).command, Command::Version);
    }
}

/// A quien se le olvida el valor de una orden o de una opción se le dice, también cuando detrás
/// viene otra opción: esa no es el valor.
#[test]
fn an_option_is_not_taken_as_the_value_of_the_word_before_it() {
    let mut accepted = Vec::new();
    for line in [
        "shot --generated",
        "--bus --demo",
        "--wallpaper --demo",
        "--settings --generated",
    ] {
        match args(line) {
            Err(error) => assert!(
                error.to_string().contains("falta el valor"),
                "{line}: {error}"
            ),
            Ok(args) => accepted.push(format!(
                "«{line}»: orden {:?}, bus {:?}, fondo {:?}, ajustes {:?}, demo {}, generated {}",
                args.command, args.bus, args.wallpaper, args.settings, args.demo, args.generated
            )),
        }
    }
    assert!(
        accepted.is_empty(),
        "se aceptaron sin error, con la opción de detrás como valor:\n{}",
        accepted.join("\n")
    );
}
