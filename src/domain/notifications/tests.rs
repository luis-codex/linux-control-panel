use std::time::Duration;

use super::*;

fn moment(hour: u8, minute: u8) -> Moment {
    Moment {
        year: 2026,
        month: 3,
        day: 14,
        weekday: 5,
        hour,
        minute,
        second: 0,
    }
}

fn notice(id: u32) -> Notice {
    Notice {
        id,
        arrived: moment(9, 0),
        message: Message {
            app: "Correo".to_string(),
            summary: format!("Aviso {id}"),
            ..Message::default()
        },
    }
}

fn with(id: u32, change: impl FnOnce(&mut Message)) -> Notice {
    let mut notice = notice(id);
    change(&mut notice.message);
    notice
}

fn ids(notices: &[Notice]) -> Vec<u32> {
    notices.iter().map(|notice| notice.id).collect()
}

#[test]
fn markup_is_removed_and_entities_are_read() {
    assert_eq!(plain("Hola <b>mundo</b>"), "Hola mundo");
    assert_eq!(
        plain("<a href=\"https://example.org\">Ver</a> el <i>enlace</i>"),
        "Ver el enlace"
    );
    assert_eq!(
        plain("Tom &amp; Jerry &lt;3 &quot;hoy&quot;"),
        "Tom & Jerry <3 \"hoy\""
    );
    assert_eq!(plain("3 < 4 > 2 y A&B"), "3 < 4 > 2 y A&B");
    assert_eq!(plain("  dos\nlíneas\t y  huecos "), "dos líneas y huecos");
    assert_eq!(plain("sin cerrar <b"), "sin cerrar <b");
}

#[test]
fn what_goes_between_angles_and_is_not_markup_stays() {
    for text in [
        "Correo de Ana <ana@example.com>",
        "Pulsa <Intro> y usa Vec<String>; si a<b y c>d",
        "un enlace sin dirección, <a b>, es texto",
    ] {
        assert_eq!(plain(text), text);
    }
    // Las marcas de la especificación se quitan también en mayúsculas o cerrándose solas.
    assert_eq!(
        plain("<B>Hola</B> <img src=\"a.png\" alt=\"foto\"/>mundo"),
        "Hola mundo"
    );
    // Un salto de línea de los de HTML separa, como uno de verdad.
    assert_eq!(plain("uno<br>dos<br/>tres"), "uno dos tres");
    // Lo que una aplicación escribió con entidades para que se viera tal cual, se ve.
    assert_eq!(plain("mira &lt;b&gt;esto&lt;/b&gt;"), "mira <b>esto</b>");
}

#[test]
fn a_text_too_long_is_cut_and_says_so() {
    assert_eq!(clipped("corto", 10), "corto");
    assert_eq!(clipped("exactas", 7), "exactas");
    assert_eq!(clipped("una frase larga", 8), "una fra…");
    assert_eq!(clipped("año tras año", 4), "año…");
    let message = Message {
        app: "a".repeat(500),
        summary: "título ".repeat(100),
        body: "<".repeat(1024 * 1024),
        ..Message::default()
    }
    .tidied();
    let letters = |text: &str| text.chars().count();
    assert_eq!(
        (
            letters(&message.app),
            letters(&message.summary),
            letters(&message.body)
        ),
        Message::LONGEST
    );
    assert!(message.summary.starts_with("título título") && message.summary.ends_with('…'));
    assert!(message.body.starts_with("<<<") && message.body.ends_with("<…"));
}

#[test]
fn a_message_is_tidied_before_it_is_shown() {
    let message = Message {
        app: " Correo ".to_string(),
        summary: "<b>Nuevo</b> mensaje".to_string(),
        body: "Primera línea\nsegunda &amp; última".to_string(),
        ..Message::default()
    }
    .tidied();
    assert_eq!(message.app, "Correo");
    assert_eq!(message.summary, "Nuevo mensaje");
    assert_eq!(message.body, "Primera línea segunda & última");
}

#[test]
fn how_long_a_notice_stays_depends_on_what_it_asks() {
    assert_eq!(notice(1).stay(), Some(Duration::from_secs(5)));
    let asks = |timeout: Timeout| with(1, |message| message.timeout = timeout).stay();
    assert_eq!(asks(Timeout::Never), None);
    assert_eq!(
        asks(Timeout::After(Duration::from_secs(8))),
        Some(Duration::from_secs(8))
    );
    // Ni un parpadeo ni media hora.
    assert_eq!(
        asks(Timeout::After(Duration::from_millis(100))),
        Some(Duration::from_secs(2))
    );
    assert_eq!(
        asks(Timeout::After(Duration::from_secs(3600))),
        Some(Duration::from_secs(30))
    );
    let critical = with(1, |message| {
        message.urgency = Urgency::Critical;
        message.timeout = Timeout::After(Duration::from_secs(3));
    });
    assert_eq!(critical.stay(), None, "lo urgente no se va solo");
}

#[test]
fn the_age_of_a_notice_reads_like_speech() {
    let notice = notice(1);
    assert_eq!(notice.age(&moment(9, 0)), "ahora");
    assert_eq!(notice.age(&moment(9, 5)), "hace 5 min");
    assert_eq!(notice.age(&moment(11, 30)), "hace 2 h");
    let later = Moment {
        day: 17,
        ..moment(10, 0)
    };
    assert_eq!(notice.age(&later), "hace 3 d");
    // Un reloj que se atrasa no da tiempos negativos.
    assert_eq!(notice.age(&moment(8, 0)), "ahora");
    // De un mes al siguiente, y de un año al siguiente, la cuenta sigue.
    let march = Moment {
        month: 3,
        day: 1,
        ..moment(0, 10)
    };
    let february = Notice {
        arrived: Moment {
            month: 2,
            day: 28,
            ..moment(23, 50)
        },
        ..notice.clone()
    };
    assert_eq!(february.age(&march), "hace 20 min");
}

#[test]
fn buttons_leave_out_the_action_of_the_whole_notice() {
    let action = |key: &str| Action {
        key: key.to_string(),
        label: key.to_uppercase(),
    };
    let notice = with(1, |message| {
        message.actions = vec![
            action(DEFAULT_ACTION),
            action("reply"),
            action("mute"),
            action("more"),
        ];
    });
    assert!(notice.has_default_action());
    let keys: Vec<&str> = notice.buttons().map(|action| action.key.as_str()).collect();
    assert_eq!(keys, ["reply", "mute"], "solo caben dos");
    assert!(!self::notice(2).has_default_action());
}

#[test]
fn a_notice_is_kept_and_shows_under_the_bar() {
    let mut center = Center::default();
    assert_eq!(
        center.post(notice(1), false),
        Posted {
            shown: true,
            closed: Vec::new()
        }
    );
    center.post(notice(2), false);
    assert_eq!(ids(center.notices()), [2, 1], "lo último, arriba");
    assert_eq!(ids(center.banners()), [2, 1]);
    assert_eq!(center.find(1).map(|notice| notice.id), Some(1));
    assert_eq!(center.find(9), None);
}

#[test]
fn with_the_center_open_a_notice_does_not_show_under_the_bar() {
    let mut center = Center::default();
    let posted = center.post(notice(1), true);
    assert!(!posted.shown);
    assert!(posted.closed.is_empty(), "sigue guardado: no se cerró");
    assert_eq!(ids(center.notices()), [1]);
    assert!(center.banners().is_empty());
}

#[test]
fn do_not_disturb_keeps_notices_without_showing_them() {
    let mut center = Center::default();
    center.set_quiet(true);
    assert!(center.is_quiet());
    assert!(!center.post(notice(1), false).shown);
    let urgent = with(2, |message| message.urgency = Urgency::Critical);
    assert!(center.post(urgent, false).shown, "lo urgente asoma igual");
    assert_eq!(ids(center.notices()), [2, 1]);
    assert_eq!(ids(center.banners()), [2]);
    // Lo que solo asoma, si no puede asomar, se da por visto.
    let passing = with(3, |message| message.transient = true);
    assert_eq!(
        center.post(passing, false),
        Posted {
            shown: false,
            closed: vec![(3, Reason::Expired)]
        }
    );
}

#[test]
fn a_passing_notice_shows_but_is_not_kept() {
    let mut center = Center::default();
    center.post(with(1, |message| message.transient = true), false);
    assert!(center.notices().is_empty());
    assert_eq!(ids(center.banners()), [1]);
    assert_eq!(
        center.expire(1),
        Some((1, Reason::Expired)),
        "al recogerse se acabó"
    );
    assert_eq!(center.expire(1), None);
}

#[test]
fn a_new_version_replaces_the_notice_and_moves_it_up() {
    let mut center = Center::default();
    center.post(notice(1), false);
    center.post(notice(2), false);
    let updated = with(1, |message| {
        message.summary = "Descarga al 80 %".to_string()
    });
    assert!(center.post(updated.clone(), false).closed.is_empty());
    assert_eq!(ids(center.notices()), [1, 2]);
    assert_eq!(center.notices()[0], updated);
    // Bajo la barra se pone al día donde estaba, sin dar saltos.
    assert_eq!(ids(center.banners()), [2, 1]);
    assert_eq!(center.banners()[1], updated);
}

#[test]
fn only_a_few_notices_show_at_once() {
    let mut center = Center::default();
    center.post(with(1, |message| message.transient = true), false);
    for id in 2..=BANNERS as u32 {
        assert!(center.post(notice(id), false).closed.is_empty());
    }
    // El más viejo deja sitio; como no se guardaba, se acabó.
    let posted = center.post(notice(10), false);
    assert_eq!(posted.closed, [(1, Reason::Expired)]);
    assert_eq!(ids(center.banners()), [10, 3, 2]);
    // Uno que sí se guardaba deja de asomar sin cerrarse.
    assert!(center.post(notice(11), false).closed.is_empty());
    assert_eq!(ids(center.banners()), [11, 10, 3]);
    assert_eq!(ids(center.notices()), [11, 10, 3, 2]);
}

#[test]
fn the_center_keeps_a_limited_number_of_notices() {
    let mut center = Center::default();
    for id in 1..=KEPT as u32 {
        center.post(notice(id), true);
    }
    assert_eq!(center.notices().len(), KEPT);
    let posted = center.post(notice(100), true);
    assert_eq!(posted.closed, [(1, Reason::Undefined)]);
    assert_eq!(center.notices().len(), KEPT);
    assert_eq!(center.notices()[0].id, 100);
    assert_eq!(center.find(1), None);
}

#[test]
fn a_banner_that_runs_out_of_time_stays_in_the_center() {
    let mut center = Center::default();
    center.post(notice(1), false);
    assert_eq!(center.expire(1), None, "sigue guardado: no se cerró");
    assert!(center.banners().is_empty());
    assert_eq!(ids(center.notices()), [1]);
}

#[test]
fn dismissing_and_withdrawing_remove_a_notice_everywhere() {
    let mut center = Center::default();
    center.post(notice(1), false);
    center.post(notice(2), false);
    assert_eq!(center.dismiss(1), Some((1, Reason::Dismissed)));
    assert_eq!(center.dismiss(1), None, "ya no estaba");
    assert!(center.withdraw(2));
    assert!(!center.withdraw(2));
    assert!(center.notices().is_empty());
    assert!(center.banners().is_empty());
}

#[test]
fn retreating_hides_what_shows_and_clearing_empties_the_center() {
    let mut center = Center::default();
    center.post(notice(1), false);
    center.post(with(2, |message| message.transient = true), false);
    assert_eq!(center.retreat(), [(2, Reason::Expired)]);
    assert!(center.banners().is_empty());
    assert_eq!(ids(center.notices()), [1]);
    center.post(notice(3), false);
    center.post(with(4, |message| message.transient = true), false);
    assert_eq!(
        center.clear(),
        [
            (4, Reason::Expired),
            (3, Reason::Dismissed),
            (1, Reason::Dismissed)
        ]
    );
    assert!(center.notices().is_empty());
    assert!(center.banners().is_empty());
}

#[test]
fn a_center_can_start_with_notices_already_kept() {
    let center = Center::holding(vec![notice(2), notice(1)]);
    assert_eq!(ids(center.notices()), [2, 1]);
    assert!(center.banners().is_empty());
    assert!(!center.is_quiet());
}

#[test]
fn every_reason_has_the_code_of_the_specification() {
    let codes = [
        Reason::Expired,
        Reason::Dismissed,
        Reason::Withdrawn,
        Reason::Undefined,
    ]
    .map(Reason::code);
    assert_eq!(codes, [1, 2, 3, 4]);
}

mod stack {
    use super::*;

    const GAP: f32 = 8.0;
    const STEP: f32 = 1.0 / 60.0;

    fn height(notice: &Notice) -> f32 {
        // Los pares son más altos: así se ve que cada uno ocupa lo suyo.
        if notice.id.is_multiple_of(2) {
            80.0
        } else {
            60.0
        }
    }

    fn run(stack: &mut Stack, wanted: &[Notice]) {
        for _ in 0..600 {
            stack.advance(wanted, height, Some(STEP));
            if stack.is_resting() {
                return;
            }
        }
        panic!("la lista no acaba de moverse");
    }

    fn tops(stack: &Stack) -> Vec<(u32, f32)> {
        stack
            .placed(false)
            .iter()
            .map(|placed| (placed.item.id, placed.top))
            .collect()
    }

    #[test]
    fn a_settled_stack_puts_every_notice_under_the_one_before() {
        let stack = Stack::settled(&[notice(1), notice(2), notice(3)], height, GAP);
        assert!(stack.is_resting());
        assert_eq!(tops(&stack), [(1, 0.0), (2, 68.0), (3, 156.0)]);
        assert_eq!(stack.extent(false), 216.0);
        assert_eq!(stack.rest_extent(), 216.0);
        // Lo siguiente iría tras el hueco del último.
        assert_eq!((stack.end(false), stack.rest_end()), (224.0, 224.0));
        for placed in stack.placed(false) {
            assert_eq!(placed.top, placed.rest);
            assert_eq!(placed.presence, 1.0);
            assert!(!placed.leaving);
            assert_eq!(placed.height, height(placed.item));
        }
    }

    #[test]
    fn a_new_notice_opens_its_gap_little_by_little() {
        let mut stack = Stack::settled(&[notice(1)], height, GAP);
        let wanted = [notice(2), notice(1)];
        stack.advance(&wanted, height, Some(0.0));
        assert_eq!(
            tops(&stack),
            [(2, 0.0), (1, 0.0)],
            "aún no ha pasado tiempo"
        );
        assert!(!stack.is_resting());
        let mut last = 0.0;
        for _ in 0..4 {
            stack.advance(&wanted, height, Some(STEP));
            let placed = stack.placed(false);
            assert!(placed[0].presence > 0.0 && placed[0].presence < 1.0);
            assert_eq!(placed[1].rest, 88.0, "ya se sabe dónde acabará");
            assert!(
                placed[1].top > last && placed[1].top < 88.0,
                "baja sin saltos"
            );
            last = placed[1].top;
        }
        run(&mut stack, &wanted);
        assert_eq!(tops(&stack), [(2, 0.0), (1, 88.0)]);
    }

    #[test]
    fn a_notice_that_leaves_closes_its_gap_and_then_is_gone() {
        let all = [notice(1), notice(2), notice(3)];
        let mut stack = Stack::settled(&all, height, GAP);
        let wanted = [notice(1), notice(3)];
        stack.advance(&wanted, height, Some(STEP));
        let placed = stack.placed(false);
        assert_eq!(placed.len(), 3, "el que se va sigue un momento");
        assert!(placed[1].leaving && placed[1].item.id == 2);
        assert_eq!(placed[1].rest, 68.0, "se va desde donde estaba");
        assert!(placed[1].presence < 1.0);
        assert_eq!(placed[2].rest, 68.0, "el de debajo ocupará su sitio");
        assert!(placed[2].top < 156.0 && placed[2].top > 68.0);
        assert_eq!(stack.rest_extent(), 128.0);
        assert_eq!(stack.rest_end(), 136.0);
        assert!(stack.extent(false) > 128.0 && stack.extent(false) < 216.0);
        run(&mut stack, &wanted);
        assert_eq!(tops(&stack), [(1, 0.0), (3, 68.0)]);
        assert_eq!(stack.extent(false), 128.0);
    }

    /// Mientras una tarjeta se ve a medias, su hueco está casi abierto: no tapa a su vecina.
    #[test]
    fn a_card_is_only_seen_once_its_gap_is_nearly_open() {
        let room = |stack: &Stack| stack.placed(false)[1].top / 88.0;
        let mut stack = Stack::settled(&[notice(1)], height, GAP);
        let wanted = [notice(2), notice(1)];
        let mut seen_midway = false;
        for _ in 0..120 {
            stack.advance(&wanted, height, Some(1.0 / 240.0));
            let shown = stack.placed(false)[0].shown;
            if shown > 0.25 && shown < 1.0 {
                seen_midway = true;
                assert!(
                    room(&stack) > 0.9,
                    "a {shown} de verse, el hueco va por {}",
                    room(&stack)
                );
            }
        }
        assert!(seen_midway);
        assert_eq!(stack.placed(false)[0].shown, 1.0);

        // Al irse, lo mismo al revés: deja de verse con el hueco aún casi entero.
        let mut gone_with_room = false;
        for _ in 0..120 {
            stack.advance(&[notice(1)], height, Some(1.0 / 240.0));
            let placed = stack.placed(false);
            if placed.len() == 2 && placed[0].shown == 0.0 && room(&stack) > 0.5 {
                gone_with_room = true;
            }
        }
        assert!(gone_with_room);
        assert_eq!(stack.placed(false).len(), 1);
    }

    #[test]
    fn the_last_notice_leaves_an_empty_stack() {
        let mut stack = Stack::settled(&[notice(1)], height, GAP);
        stack.advance(&[], height, Some(STEP));
        assert!(!stack.is_empty() && !stack.is_resting());
        assert_eq!(stack.rest_extent(), 0.0);
        run(&mut stack, &[]);
        assert!(stack.is_empty());
        assert_eq!(stack.extent(false), 0.0);
    }

    #[test]
    fn a_notice_that_comes_back_while_leaving_stays() {
        let mut stack = Stack::settled(&[notice(1)], height, GAP);
        for _ in 0..3 {
            stack.advance(&[], height, Some(STEP));
        }
        let midway = stack.placed(false)[0].presence;
        assert!(midway > 0.0 && midway < 1.0);
        stack.advance(&[notice(1)], height, Some(STEP));
        let back = stack.placed(false)[0];
        assert!(!back.leaving);
        // El muelle conserva el impulso que traía: no salta ni a cero ni a uno.
        assert!(
            (back.presence - midway).abs() < 0.2,
            "vuelve desde donde iba"
        );
        assert!(back.presence > 0.0 && back.presence < 1.0);
        run(&mut stack, &[notice(1)]);
        assert_eq!(tops(&stack), [(1, 0.0)]);
    }

    #[test]
    fn a_new_version_of_a_notice_changes_what_it_says_in_place() {
        let mut stack = Stack::settled(&[notice(1), notice(3)], height, GAP);
        let updated = with(3, |message| message.summary = "Otra cosa".to_string());
        stack.advance(&[notice(1), updated.clone()], height, Some(STEP));
        assert!(stack.is_resting(), "no entra ni sale nadie");
        assert_eq!(stack.placed(false)[1].item, &updated);
    }

    #[test]
    fn without_transition_everything_arrives_and_leaves_at_once() {
        let mut stack = Stack::new(GAP);
        stack.advance(&[notice(1), notice(2)], height, None);
        assert!(stack.is_resting());
        assert_eq!(tops(&stack), [(1, 0.0), (2, 68.0)]);
        stack.advance(&[notice(2)], height, None);
        assert_eq!(tops(&stack), [(2, 0.0)]);
    }

    #[test]
    fn with_less_motion_notices_fade_but_do_not_slide() {
        let mut stack = Stack::settled(&[notice(1), notice(3)], height, GAP);
        let wanted = [notice(2), notice(3)];
        stack.advance(&wanted, height, Some(STEP));
        let placed = stack.placed(true);
        // El que entra y el que queda ya están en su sitio; el que se va no ocupa hueco.
        let seen: Vec<(u32, f32)> = placed
            .iter()
            .map(|placed| (placed.item.id, placed.top))
            .collect();
        assert_eq!(seen, [(1, 0.0), (2, 0.0), (3, 88.0)]);
        assert!(placed[0].leaving && placed[0].presence < 1.0);
        assert!(placed[1].presence > 0.0 && placed[1].presence < 1.0);
        // Y se funden con su presencia, sin esperar a ningún hueco.
        assert_eq!(placed[1].shown, placed[1].presence);
        assert_eq!(stack.extent(true), stack.rest_extent());
    }
}
