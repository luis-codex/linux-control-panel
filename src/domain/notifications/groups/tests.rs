use super::*;
use crate::domain::clock::Moment;
use crate::domain::notifications::{Message, Reason, Stack};

fn notice(id: u32, app: &str) -> Notice {
    Notice {
        id,
        arrived: Moment {
            year: 2026,
            month: 3,
            day: 14,
            weekday: 5,
            hour: 9,
            minute: 0,
            second: 0,
        },
        message: Message {
            app: app.to_string(),
            summary: format!("Aviso {id}"),
            ..Message::default()
        },
    }
}

/// Del más nuevo al más viejo, como los guarda el centro.
fn center(notices: &[(u32, &str)]) -> Center {
    Center::holding(notices.iter().map(|(id, app)| notice(*id, app)).collect())
}

/// Cada renglón en pocas letras: `C3` un aviso, `T5+2` el de arriba de un grupo plegado con
/// dos detrás, `P:Correo+2` lo que asoma de ellos y `H:Correo` la cabecera de uno desplegado.
fn told(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|row| match row {
            Row::Head(app) => format!("H:{app}"),
            Row::Card(notice) => format!("C{}", notice.id),
            Row::Top(notice, behind) => format!("T{}+{behind}", notice.id),
            Row::Pile(app, behind) => format!("P:{app}+{behind}"),
        })
        .collect()
}

#[test]
fn notices_go_together_by_who_sent_them_with_the_newest_group_first() {
    let center = center(&[(5, "Correo"), (4, "Chat"), (3, "Correo"), (2, ""), (1, "")]);
    let groups: Vec<(&str, Vec<u32>)> = center
        .groups()
        .into_iter()
        .map(|group| (group.app, group.notices.iter().map(|n| n.id).collect()))
        .collect();
    assert_eq!(
        groups,
        [
            ("Correo", vec![5, 3]),
            ("Chat", vec![4]),
            // Quien no dice quién es no se junta con nadie.
            ("", vec![2]),
            ("", vec![1]),
        ]
    );
    assert_eq!(center.count_of("Correo"), 2);
}

#[test]
fn a_folded_group_shows_its_newest_notice_and_how_many_are_behind() {
    let center = center(&[(5, "Correo"), (4, "Chat"), (3, "Correo"), (2, "Correo")]);
    assert_eq!(
        told(&center.rows(|_| false)),
        ["T5+2", "P:Correo+2", "C4"],
        "un grupo de uno es ese aviso, sin más"
    );
    assert_eq!(
        told(&center.rows(|app| app == "Correo")),
        ["H:Correo", "C5", "C3", "C2", "C4"]
    );
    // Desplegar el de uno solo no le pone cabecera.
    assert_eq!(
        told(&center.rows(|app| app == "Chat")),
        ["T5+2", "P:Correo+2", "C4"]
    );
}

#[test]
fn clearing_a_group_removes_only_the_notices_of_that_application() {
    let mut center = center(&[(5, "Correo"), (4, "Chat"), (3, "Correo"), (2, "")]);
    assert_eq!(
        center.dismiss_app("Correo"),
        [(5, Reason::Dismissed), (3, Reason::Dismissed)]
    );
    assert_eq!(told(&center.rows(|_| false)), ["C4", "C2"]);
    assert_eq!(center.dismiss_app("Correo"), []);
    assert_eq!(center.dismiss_app(""), [], "los sueltos no son un grupo");
    assert_eq!(center.notices().len(), 2);
}

/// Al desplegar un grupo, el aviso que ya se veía no vuelve a entrar: es el mismo renglón. La
/// cabecera y los demás sí llegan, y lo que asomaba se va.
#[test]
fn unfolding_keeps_the_notice_on_top_where_it_was() {
    let center = center(&[(3, "Correo"), (2, "Correo"), (1, "Correo")]);
    let height = |row: &Row| match row {
        Row::Pile(..) => 8.0,
        _ => 60.0,
    };
    let mut stack = Stack::new(8.0);
    stack.advance(&center.rows(|_| false), height, None);
    stack.advance(&center.rows(|_| true), height, Some(0.0));
    let now: Vec<(String, bool, bool)> = stack
        .placed(false)
        .iter()
        .map(|placed| {
            let said = told(std::slice::from_ref(placed.item)).remove(0);
            (said, placed.presence >= 1.0, placed.leaving)
        })
        .collect();
    assert_eq!(
        now,
        [
            ("H:Correo".to_string(), false, false),
            ("C3".to_string(), true, false),
            ("P:Correo+2".to_string(), true, true),
            ("C2".to_string(), false, false),
            ("C1".to_string(), false, false),
        ]
    );
}
