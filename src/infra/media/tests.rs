use super::*;

#[test]
fn a_line_of_playerctl_gives_the_track() {
    let said = "Paused\tNoche abierta\tRadio Lab\tfile:///tmp/caratula-1234\n";
    assert_eq!(
        parse_track(said),
        Some(NowPlaying {
            title: "Noche abierta".to_string(),
            artist: "Radio Lab".to_string(),
            playing: false,
            artwork: Some(PathBuf::from("/tmp/caratula-1234")),
        })
    );
    let playing = parse_track("Playing\tUn podcast\t\t\n").expect("hay algo puesto");
    assert!(playing.playing);
    assert_eq!((playing.artist.as_str(), playing.artwork), ("", None));
}

#[test]
fn nothing_on_is_not_a_track() {
    assert_eq!(parse_track(""), None);
    assert_eq!(parse_track("\n"), None);
    assert_eq!(parse_track("Stopped\t\t\t\n"), None);
}

#[test]
fn only_local_artwork_is_used() {
    assert_eq!(
        local_file("file:///home/ana/M%C3%BAsica/car%C3%A1tula%20uno.jpg"),
        Some(PathBuf::from("/home/ana/Música/carátula uno.jpg"))
    );
    assert_eq!(local_file("https://i.scdn.co/image/abc"), None);
    assert_eq!(local_file("file://relativa.png"), None);
    assert_eq!(
        local_file("file:///tmp/100%.png"),
        Some(PathBuf::from("/tmp/100%.png")),
        "un % suelto se deja como está"
    );
}
