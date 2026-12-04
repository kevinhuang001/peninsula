use super::*;

pub(super) fn sample(playing: bool, seconds: f64, now: Instant) -> Playback {
    Playback {
        session: "player".into(),
        track: Track {
            title: "示例歌曲".into(),
            artist: "示例艺人".into(),
            album: String::new(),
            file: None,
            duration: Some(100.0),
        },
        playing,
        controls: platform::Controls::default(),
        position: seconds,
        rate: 1.0,
        observed: now,
        audio_level: None,
        artwork: None,
    }
}

#[test]
fn player_must_be_detected_playing_before_its_widget_or_capsule_appears() {
    let mut music = MusicExtension::default();
    let id = ExtensionId::builtin(WIDGET_ID);
    let now = Instant::now();
    assert!(!music.set_playback(Some(sample(false, 0.0, now))));
    assert_eq!(music.widget_visibility(&id), WidgetVisibility::Hidden);
    assert!(music.widget_view(&id).is_none());
    assert!(music.capsule_views().is_empty());

    assert!(music.set_playback(Some(sample(true, 1.0, now))));
    assert_eq!(music.widget_visibility(&id), WidgetVisibility::Visible);
    assert!(music.widget_view(&id).is_some());
    assert_eq!(
        music.capsule_views()[0].visibility,
        CapsuleVisibility::Visible
    );

    assert!(music.set_playback(Some(sample(false, 2.0, now))));
    assert_eq!(music.widget_visibility(&id), WidgetVisibility::Visible);
    assert!(music.set_playback(None));
    assert_eq!(music.widget_visibility(&id), WidgetVisibility::Hidden);
    assert!(music.capsule_views().is_empty());
}

#[test]
fn capsule_lyric_follows_playback_seek_and_pause() {
    let mut music = MusicExtension::default();
    let now = Instant::now();
    music.set_playback(Some(sample(true, 0.0, now)));
    music.lyric_result = Some(Ok(Some(Arc::new(Lyrics::Synced(vec![
        lyrics::Line {
            at: 0.5,
            text: "第一句".into(),
        },
        lyrics::Line {
            at: 1.5,
            text: "第二句".into(),
        },
    ])))));
    assert_eq!(
        music.poll(now + Duration::from_secs(1)).invalidated.len(),
        2
    );
    assert_eq!(music.capsule_views()[0].min_width, CAPSULE_LYRIC_MIN_WIDTH);
    assert!(music.capsule_views()[0].fit_width);
    assert!(music.capsule_views()[0]
        .tooltip
        .as_deref()
        .unwrap()
        .starts_with("第一句"));
    assert_eq!(
        music.poll(now + Duration::from_secs(2)).invalidated.len(),
        2
    );
    assert!(music.capsule_views()[0]
        .tooltip
        .as_deref()
        .unwrap()
        .starts_with("第二句"));

    music.set_playback(Some(sample(false, 1.0, now + Duration::from_secs(2))));
    music.poll(now + Duration::from_secs(10));
    assert_eq!(music.active_line, Some(0));
}
