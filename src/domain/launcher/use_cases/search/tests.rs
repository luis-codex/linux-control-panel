use super::*;
use crate::domain::memory::demo;

fn search(query: &str, limit: usize) -> Vec<String> {
    let command = Command {
        query: query.to_string(),
        limit,
    };
    execute(command, &demo::apps())
        .hits
        .into_iter()
        .map(|hit| match hit {
            Hit::Answer { result } => format!("= {result}"),
            Hit::App(app) => app.name,
            Hit::Web { query } => format!("web: {query}"),
        })
        .collect()
}

#[test]
fn what_is_typed_finds_apps_and_offers_the_web_last() {
    assert_eq!(
        search("pan", 6),
        ["Pantalla", "Panel de control", "web: pan"]
    );
}

#[test]
fn nothing_typed_gives_nothing() {
    assert!(search("", 6).is_empty());
    assert!(search("   ", 6).is_empty());
}

#[test]
fn the_web_row_is_there_even_when_no_app_matches() {
    assert_eq!(search("  qwertyuiop ", 6), ["web: qwertyuiop"]);
}

#[test]
fn the_results_never_take_more_rows_than_fit() {
    assert_eq!(search("a", 3).len(), 3);
    assert_eq!(search("pan", 2), ["Pantalla", "web: pan"]);
    assert_eq!(search("pan", 1), ["web: pan"]);
    assert!(search("pan", 0).is_empty());
}

#[test]
fn an_app_is_found_by_its_other_names() {
    assert_eq!(search("files", 6), ["Archivos", "web: files"]);
    assert_eq!(search("musica", 6), ["Música", "web: musica"]);
}

#[test]
fn a_sum_gives_its_result_first() {
    assert_eq!(search("12*7", 6), ["= 84", "web: 12*7"]);
    assert_eq!(search(" 15% de 80 ", 6), ["= 12", "web: 15% de 80"]);
    // Un número solo, o una cuenta a medias, no es una cuenta.
    assert_eq!(search("42", 6), ["web: 42"]);
    assert_eq!(search("12*", 6), ["web: 12*"]);
}

#[test]
fn the_result_of_a_sum_takes_one_of_the_rows() {
    assert_eq!(search("1+1", 2), ["= 2", "web: 1+1"]);
    assert_eq!(search("1+1", 1), ["web: 1+1"]);
    assert!(search("1+1", 0).is_empty());
}
