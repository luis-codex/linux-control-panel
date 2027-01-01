use super::*;

const HERE: Reading<'static> = Reading {
    language: "es",
    also: &[],
    desktops: &["Hyprland"],
};

const FILES: &str = "\
# Un gestor de archivos
[Desktop Entry]
Type=Application
Name=Files
Name[es]=Archivos
Name[eo]=Dosieroj
GenericName=File Manager
GenericName[es_ES]=Gestor de archivos
Keywords=folder;manager;
Keywords[es]=carpeta;gestor;
Exec=nautilus --new-window %U
Icon=org.gnome.Nautilus
StartupWMClass=org.gnome.Nautilus
Terminal=false

[Desktop Action new-window]
Name=New Window
Exec=nautilus --new-window
";

fn entry(body: &str) -> Option<AppEntry> {
    parse(
        "app",
        &format!("[Desktop Entry]\nType=Application\n{body}"),
        HERE,
    )
}

#[test]
fn an_entry_gives_its_name_command_icon_and_window_class() {
    let app = parse("org.gnome.Nautilus", FILES, HERE).expect("es una aplicación");
    assert_eq!(app.id, "org.gnome.Nautilus");
    assert_eq!(app.name, "Archivos", "en el idioma preferido");
    assert_eq!(app.command, ["nautilus", "--new-window"]);
    assert_eq!(app.icon.as_deref(), Some("org.gnome.Nautilus"));
    assert_eq!(app.window_class.as_deref(), Some("org.gnome.Nautilus"));
    assert!(!app.terminal);
    assert_eq!(
        app.aliases,
        [
            "Files",
            "File Manager",
            "Gestor de archivos",
            "folder",
            "manager",
            "carpeta",
            "gestor"
        ],
        "se la puede buscar por sus otros nombres, pero no en esperanto"
    );
}

#[test]
fn without_a_translation_the_plain_name_is_used() {
    let english = Reading {
        language: "en",
        ..HERE
    };
    let app = parse("org.gnome.Nautilus", FILES, english).expect("es una aplicación");
    assert_eq!(app.name, "Files");
    assert!(!app.aliases.contains(&"Files".to_string()));
    assert!(!app.aliases.contains(&"Archivos".to_string()));
}

/// El sistema puede estar en inglés y el usuario buscar en español.
#[test]
fn an_app_can_be_searched_in_other_languages_than_the_one_it_shows() {
    let bilingual = Reading {
        language: "en",
        also: &["es"],
        ..HERE
    };
    let app = parse("org.gnome.Nautilus", FILES, bilingual).expect("es una aplicación");
    assert_eq!(app.name, "Files");
    assert!(app.aliases.contains(&"Archivos".to_string()));
    assert!(app.aliases.contains(&"carpeta".to_string()));
}

#[test]
fn hidden_entries_and_those_of_other_desktops_are_left_out() {
    assert!(entry("Name=A\nExec=a").is_some());
    assert!(entry("Name=A\nExec=a\nNoDisplay=true").is_none());
    assert!(entry("Name=A\nExec=a\nHidden=true").is_none());
    assert!(entry("Name=A\nExec=a\nOnlyShowIn=GNOME;KDE;").is_none());
    assert!(entry("Name=A\nExec=a\nOnlyShowIn=GNOME;Hyprland;").is_some());
    assert!(entry("Name=A\nExec=a\nNotShowIn=Hyprland;").is_none());
    assert!(entry("Name=A").is_none(), "sin Exec no hay qué lanzar");
    assert!(entry("Exec=a").is_none(), "sin nombre no hay qué enseñar");
    assert!(parse("link", "[Desktop Entry]\nType=Link\nName=A\nURL=x", HERE).is_none());
}

/// La orden de una aplicación que se llama «Mi visor» y no dice su icono.
fn words(exec: &str) -> Vec<String> {
    split_exec(exec, "Mi visor", None)
}

#[test]
fn the_command_loses_its_field_codes_and_keeps_its_quotes() {
    assert_eq!(words("firefox %u"), ["firefox"]);
    assert_eq!(
        words(r#""/opt/My App/run" --title "Hola mundo" %F"#),
        ["/opt/My App/run", "--title", "Hola mundo"]
    );
    assert_eq!(
        words(r#"sh -c "echo \"hi\" \$HOME""#),
        ["sh", "-c", r#"echo "hi" $HOME"#]
    );
    assert_eq!(words("printf 100%% \"\""), ["printf", "100%", ""]);
    assert_eq!(words("  spaced   out  "), ["spaced", "out"]);
    assert!(words("%U").is_empty());
}

#[test]
fn the_command_is_read_the_way_the_shell_reads_it() {
    // Fuera de comillas la barra protege a la letra que la sigue.
    assert_eq!(
        words(r"wine C:\\Juegos\\Mi\ juego.exe a\ b"),
        ["wine", r"C:\Juegos\Mi juego.exe", "a b"]
    );
    assert_eq!(words(r"sola\"), [r"sola\"], "la última no protege a nadie");
    // Las comillas simples agrupan, y dentro nada significa nada.
    assert_eq!(
        words(r#"sh -c 'echo "$HOME" %c \n' fin"#),
        ["sh", "-c", r#"echo "$HOME" %c \n"#, "fin"]
    );
    assert_eq!(words("a'b c'd ''"), ["ab cd", ""]);
    // Dentro de las dobles la barra solo protege a las que ahí significan algo.
    assert_eq!(
        words(r#""C:\Archivos de programa\juego.exe" "a\\b\`c""#),
        [r"C:\Archivos de programa\juego.exe", r"a\b`c"]
    );
}

#[test]
fn the_field_codes_for_the_name_and_the_icon_are_filled_in() {
    assert_eq!(
        words("visor --caption %c %U"),
        ["visor", "--caption", "Mi visor"],
        "el nombre es un solo argumento aunque lleve espacios"
    );
    assert_eq!(words("visor --title=%c"), ["visor", "--title=Mi visor"]);
    assert_eq!(
        words("visor %i %f"),
        ["visor"],
        "sin icono no hay qué decir"
    );
    assert_eq!(
        split_exec("visor %i -caption %c", "Visor", Some("org.ejemplo.Visor")),
        ["visor", "--icon", "org.ejemplo.Visor", "-caption", "Visor"]
    );
    let app = entry("Name=Viewer\nName[es]=Visor\nIcon=visor\nExec=visor %i --caption %c")
        .expect("es una aplicación");
    assert_eq!(
        app.command,
        ["visor", "--icon", "visor", "--caption", "Visor"],
        "con el nombre que se enseña"
    );
}

#[test]
fn the_name_shown_is_the_most_precise_one_for_the_system() {
    const NAMES: &str = "Name=Files\nName[pt]=Ficheiros\nName[pt_BR]=Arquivos\n\
        Name[sr]=Датотеке\nName[sr@latin]=Datoteke\nName[sr_RS.UTF-8@latin]=Fajlovi\n\
        Name[en_GB]=Filing Cabinet\nExec=files";
    let shown = |language: &'static str| {
        let reading = Reading { language, ..HERE };
        let text = format!("[Desktop Entry]\nType=Application\n{NAMES}");
        parse("files", &text, reading).expect("aplicación").name
    };
    let names = [
        "pt_BR",
        "pt_PT",
        "pt",
        "sr_RS@latin",
        "sr_ME@latin",
        "sr_RS",
        "en_US",
        "en_GB",
    ]
    .map(|language| format!("{language}: {}", shown(language)));
    assert_eq!(
        names,
        [
            "pt_BR: Arquivos",
            "pt_PT: Ficheiros",
            "pt: Ficheiros",
            // La codificación que lleve la clave no cuenta.
            "sr_RS@latin: Fajlovi",
            "sr_ME@latin: Datoteke",
            "sr_RS: Датотеке",
            // El nombre de otro país no es el de este.
            "en_US: Files",
            "en_GB: Filing Cabinet",
        ]
    );
    // Para buscarla sí vale el de cualquier país de su idioma.
    let reading = Reading {
        language: "pt_PT",
        ..HERE
    };
    let text = format!("[Desktop Entry]\nType=Application\n{NAMES}");
    let app = parse("files", &text, reading).expect("aplicación");
    assert_eq!(app.aliases, ["Files", "Arquivos"]);
}

#[test]
fn escapes_in_values_are_undone() {
    let app = entry("Name=Dos\\spalabras\nExec=run").expect("es una aplicación");
    assert_eq!(app.name, "Dos palabras");
}

#[test]
fn a_terminal_program_says_so() {
    let app = entry("Name=htop\nExec=htop\nTerminal=true").expect("es una aplicación");
    assert!(app.terminal);
}
