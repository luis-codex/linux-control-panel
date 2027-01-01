use super::*;
use crate::domain::recording::{Fps, Quality};

#[test]
fn the_text_is_plain_toml_a_person_can_edit() {
    let settings = Settings {
        theme: ThemeKind::Vibrancy,
        menu_bar: BarStyle::WithBackground,
        ..Settings::default()
    };
    let text = settings.encode().expect("codificar");
    assert_eq!(
        text,
        "theme = \"vibrancy\"\nmenu_bar = \"with-background\"\nsystem_monitor = true\n\n\
         [recording]\nquality = \"very-high\"\nfps = 60\nsystem_audio = true\nmicrophone = false\n"
    );
    assert_eq!(Settings::decode(&text).expect("leer"), settings);
}

#[test]
fn every_choice_survives_the_round_trip() {
    for theme in ThemeKind::ALL {
        for menu_bar in BarStyle::ALL {
            for quality in Quality::ALL {
                for (fps, sound) in Fps::CHOICES.into_iter().zip([true, false, true]) {
                    let settings = Settings {
                        theme,
                        menu_bar,
                        system_monitor: !sound,
                        recording: Recording {
                            quality,
                            fps,
                            system_audio: sound,
                            microphone: !sound,
                        },
                    };
                    let text = settings.encode().expect("codificar");
                    assert_eq!(Settings::decode(&text).expect("leer"), settings);
                }
            }
        }
    }
}

#[test]
fn a_missing_key_keeps_its_default() {
    assert_eq!(Settings::decode("").expect("leer"), Settings::default());
    assert_eq!(
        Settings::decode("theme = \"vibrancy\"\n").expect("leer"),
        Settings {
            theme: ThemeKind::Vibrancy,
            ..Settings::default()
        }
    );
    // De la grabación puede venir solo una parte.
    let partly = Settings::decode("[recording]\nmicrophone = true\nfps = 30\n").expect("leer");
    assert_eq!(
        partly.recording,
        Recording {
            microphone: true,
            fps: Fps::from(30),
            ..Recording::default()
        }
    );
    assert!(partly.system_monitor, "el monitor viene puesto");
}

/// El modo claro u oscuro se guardaba aquí antes de seguir al sistema.
#[test]
fn a_file_from_an_older_version_still_loads() {
    let old = "theme = \"vibrancy\"\nappearance = \"light\"\nmenu_bar = \"with-background\"\n";
    assert_eq!(
        Settings::decode(old).expect("leer"),
        Settings {
            theme: ThemeKind::Vibrancy,
            menu_bar: BarStyle::WithBackground,
            ..Settings::default()
        }
    );
}

#[test]
fn an_unknown_theme_is_an_error() {
    assert!(Settings::decode("theme = \"aqua\"\n").is_err());
    assert!(Settings::decode("[recording]\nquality = \"mejor\"\n").is_err());
}

/// Un número de fotogramas fuera de lo que admite el grabador no tira el archivo entero.
#[test]
fn a_frame_rate_out_of_range_is_brought_in() {
    let wild = Settings::decode("[recording]\nfps = 100000\n").expect("leer");
    assert_eq!(wild.recording.fps.get(), 240);
    let custom = Settings::decode("[recording]\nfps = 75\n").expect("leer");
    assert_eq!(custom.recording.fps.get(), 75);
}
