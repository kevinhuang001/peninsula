use super::*;
fn music(now: Instant) -> MusicExtension {
    let mut music = MusicExtension::default();
    music.set_playback(Some(super::tests::sample(true, 0.0, now)));
    music.lyric_result = Some(Ok(Some(Arc::new(Lyrics::Synced(vec![
        lyrics::Line {
            at: 0.125,
            text: "第一句".into(),
        },
        lyrics::Line {
            at: 0.275,
            text: "第二句".into(),
        },
        lyrics::Line {
            at: 2.0,
            text: "第三句".into(),
        },
    ])))));
    music
}
#[test]
fn deadlines_follow_subsecond_boundaries_rate_pause_and_backward_seek() {
    let now = Instant::now();
    let mut music = music(now);
    assert_eq!(
        music.poll(now).schedule[0].deadline,
        now + Duration::from_millis(125)
    );
    music.poll(now + Duration::from_millis(124));
    assert_eq!(music.active_line, None);
    let output = music.poll(now + Duration::from_millis(125));
    assert_eq!(music.active_line, Some(0));
    assert_eq!(
        output.schedule[0].deadline,
        now + Duration::from_millis(275)
    );
    let mut playback = super::tests::sample(true, 0.125, now + Duration::from_millis(125));
    playback.rate = 2.0;
    assert!(music.set_playback(Some(playback)));
    assert_eq!(
        music.poll(now + Duration::from_millis(125)).schedule[0].deadline,
        now + Duration::from_millis(200)
    );
    music.set_playback(Some(super::tests::sample(false, 0.2, now)));
    assert!(music.poll(now + Duration::from_secs(5)).schedule.is_empty());
    assert_eq!(music.active_line, Some(0));
    music.set_playback(Some(super::tests::sample(
        true,
        0.0,
        now + Duration::from_secs(5),
    )));
    music.poll(now + Duration::from_secs(5));
    assert_eq!(music.active_line, None);
}
