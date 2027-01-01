use super::*;
use crate::domain::memory::demo;

#[test]
fn the_front_app_is_named_after_its_entry() {
    let apps = demo::apps();
    assert_eq!(app_name(&apps, "org.gnome.Nautilus"), "Archivos");
    assert_eq!(app_name(&apps, "ORG.GNOME.NAUTILUS"), "Archivos");
    assert_eq!(
        app_name(&apps, "nautilus"),
        "Archivos",
        "por el final del id"
    );
    assert_eq!(
        app_name(&apps, "Navigator"),
        "Navegador web",
        "por su clase"
    );
}

#[test]
fn an_unknown_window_class_is_tidied_up() {
    assert_eq!(app_name(&[], "com.mitchellh.ghostty"), "Ghostty");
    assert_eq!(app_name(&[], "kitty"), "Kitty");
    assert_eq!(app_name(&[], ""), "");
}

#[test]
fn a_web_search_keeps_the_query_inside_the_address() {
    assert_eq!(
        web_search_url("año nuevo & más"),
        "https://duckduckgo.com/?q=a%C3%B1o+nuevo+%26+m%C3%A1s"
    );
    assert_eq!(
        web_search_url("rust-lang.org"),
        "https://duckduckgo.com/?q=rust-lang.org"
    );
}
