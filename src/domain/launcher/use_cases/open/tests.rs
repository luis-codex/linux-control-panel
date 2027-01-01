use super::*;
use crate::domain::launcher::AppEntry;
use crate::domain::memory::{Launch, MemoryDesktop};

fn app(command: &[&str], terminal: bool) -> Hit {
    Hit::App(AppEntry {
        name: "Prueba".to_string(),
        command: command.iter().map(|word| word.to_string()).collect(),
        terminal,
        ..AppEntry::default()
    })
}

#[test]
fn an_app_is_launched_with_its_command() {
    let desktop = MemoryDesktop::new(None, None);
    let hit = app(&["nautilus", "--new-window"], false);
    let response = execute(Command { hit }, &desktop).expect("abrir");
    assert_eq!(response.launched, ["nautilus", "--new-window"]);
    assert_eq!(
        desktop.launched(),
        [Launch {
            command: vec!["nautilus".to_string(), "--new-window".to_string()],
            in_terminal: false,
        }]
    );
}

#[test]
fn a_terminal_program_is_launched_inside_a_terminal() {
    let desktop = MemoryDesktop::new(None, None);
    execute(
        Command {
            hit: app(&["htop"], true),
        },
        &desktop,
    )
    .expect("abrir");
    assert!(desktop.launched()[0].in_terminal);
}

#[test]
fn a_web_search_opens_the_address_in_the_browser() {
    let desktop = MemoryDesktop::new(None, None);
    let hit = Hit::Web {
        query: "gatos y perros".to_string(),
    };
    let response = execute(Command { hit }, &desktop).expect("abrir");
    assert_eq!(
        response.launched,
        ["xdg-open", "https://duckduckgo.com/?q=gatos+y+perros"]
    );
}

#[test]
fn an_app_with_nothing_to_run_is_an_error_and_launches_nothing() {
    let desktop = MemoryDesktop::new(None, None);
    let error = execute(
        Command {
            hit: app(&[], false),
        },
        &desktop,
    )
    .expect_err("no hay orden");
    assert_eq!(
        error,
        OpenError::NothingToRun {
            app: "Prueba".to_string()
        }
    );
    assert!(desktop.launched().is_empty());
}

#[test]
fn the_result_of_a_sum_goes_to_the_clipboard() {
    let desktop = MemoryDesktop::new(None, None);
    let hit = Hit::Answer {
        result: "-0.5".to_string(),
    };
    let response = execute(Command { hit }, &desktop).expect("copiar");
    assert_eq!(response.launched, ["wl-copy", "--", "-0.5"]);
    assert!(!desktop.launched()[0].in_terminal);
}
