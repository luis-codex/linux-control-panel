use super::*;

#[test]
fn the_timer_reads_like_a_stopwatch() {
    let told = |seconds: u64| timer(Duration::from_secs(seconds));
    assert_eq!(told(0), "0:00");
    assert_eq!(told(7), "0:07");
    assert_eq!(told(59), "0:59");
    assert_eq!(told(60), "1:00");
    assert_eq!(told(12 * 60 + 34), "12:34");
    assert_eq!(told(3600), "1:00:00");
    assert_eq!(told(3600 + 2 * 60 + 3), "1:02:03");
    assert_eq!(timer(Duration::from_millis(7_999)), "0:07", "no redondea");
}

#[test]
fn the_wait_for_the_next_second_ends_just_past_it() {
    for millis in [0, 1, 250, 999, 1_000, 61_400] {
        let elapsed = Duration::from_millis(millis);
        let wait = until_next_second(elapsed);
        assert!(wait > Duration::ZERO && wait <= Duration::from_millis(1_015));
        assert_ne!(timer(elapsed + wait), timer(elapsed), "{millis} ms");
        assert_eq!(
            timer(elapsed + wait - Duration::from_millis(16)),
            timer(elapsed),
            "{millis} ms: ni un segundo de más"
        );
    }
}

#[test]
fn out_of_the_box_it_records_the_computer_but_not_the_microphone() {
    let recording = Recording::default();
    assert_eq!(recording.quality, Quality::VeryHigh);
    assert_eq!(recording.fps.get(), 60);
    assert!(recording.system_audio && !recording.microphone);
    assert_eq!(recording.audio(), "system");
}

#[test]
fn the_sound_is_named_by_where_it_comes_from() {
    let with = |system_audio, microphone| {
        Recording {
            system_audio,
            microphone,
            ..Recording::default()
        }
        .audio()
    };
    assert_eq!(with(true, true), "system+mic");
    assert_eq!(with(false, true), "mic");
    assert_eq!(with(false, false), "none");
}

#[test]
fn a_frame_rate_written_by_hand_is_brought_into_range() {
    assert_eq!(Fps::from(75).get(), 75);
    assert_eq!(Fps::from(0).get(), 5);
    assert_eq!(Fps::from(-30).get(), 5);
    assert_eq!(Fps::from(1_000).get(), 240);
    assert_eq!(Fps::from(i64::MAX).get(), 240);
    assert!(Fps::CHOICES.contains(&Fps::default()));
}

#[test]
fn every_quality_has_its_own_name() {
    for (index, quality) in Quality::ALL.into_iter().enumerate() {
        for other in &Quality::ALL[index + 1..] {
            assert_ne!(quality.slug(), other.slug());
            assert_ne!(quality.label(), other.label());
        }
    }
}
