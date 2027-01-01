use super::*;

fn app(name: &str, aliases: &[&str], program: &str) -> AppEntry {
    AppEntry {
        name: name.to_string(),
        aliases: aliases.iter().map(|alias| alias.to_string()).collect(),
        command: vec![program.to_string()],
        ..AppEntry::default()
    }
}

/// Los nombres, del que mejor responde a `query` al que peor.
fn ranked<'a>(query: &str, apps: &'a [AppEntry]) -> Vec<&'a str> {
    let mut found: Vec<(u32, &str)> = apps
        .iter()
        .filter_map(|app| Some((score(&fold(query), app)?, app.name.as_str())))
        .collect();
    found.sort_by_key(|found| std::cmp::Reverse(found.0));
    found.into_iter().map(|(_, name)| name).collect()
}

#[test]
fn the_start_of_the_name_beats_the_middle_and_the_other_names() {
    let apps = [
        app("Campfire", &[], "campfire"),
        app("Web Browser", &["Firefox"], "browser"),
        app("Firefox", &[], "firefox"),
        app("Good Fire", &[], "goodfire"),
        app("Calculator", &[], "calc"),
    ];
    assert_eq!(
        ranked("fire", &apps),
        ["Firefox", "Good Fire", "Campfire", "Web Browser"]
    );
}

#[test]
fn accents_and_capitals_do_not_matter() {
    let apps = [app("Música", &[], "music")];
    assert_eq!(ranked("MUSICA", &apps), ["Música"]);
    assert_eq!(ranked("músi", &apps), ["Música"]);
}

#[test]
fn among_equals_the_shorter_name_wins() {
    let apps = [
        app("Panel de control", &[], "panel"),
        app("Pantalla", &[], "ajustes"),
    ];
    assert_eq!(ranked("pan", &apps), ["Pantalla", "Panel de control"]);
}

#[test]
fn a_program_name_and_scattered_letters_also_count() {
    let apps = [
        app("Terminal", &[], "/usr/bin/kitty"),
        app("Firefox", &[], "firefox"),
    ];
    assert_eq!(ranked("kit", &apps), ["Terminal"]);
    assert_eq!(ranked("ffx", &apps), ["Firefox"]);
    assert!(ranked("zzz", &apps).is_empty());
    assert!(ranked("", &apps).is_empty());
}
