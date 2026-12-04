use super::*;
#[test]
fn seek_sends_position_to_backend_and_updates_paused_playback_and_lyrics() {
    let now = Instant::now();
    let (sender, receiver) = mpsc::channel();
    let mut music = MusicExtension {
        controller: Some(sender),
        ..Default::default()
    };
    let mut playback = super::tests::sample(false, 10.0, now);
    playback.controls.seek = true;
    music.playback = Some(playback);
    music.lyric_result = Some(Ok(Some(Arc::new(Lyrics::Synced(vec![
        lyrics::Line {
            at: 0.0,
            text: "first".into(),
        },
        lyrics::Line {
            at: 50.0,
            text: "second".into(),
        },
    ])))));
    music.on_action(
        Action::SetProgress {
            key: "seek".into(),
            basis_points: 7500,
        },
        now,
    );
    assert_eq!(receiver.try_recv().unwrap().1, Command::Seek(75_000));
    assert_eq!(music.playback.as_ref().unwrap().position_at(now), 75.0);
    assert!(!music.playback.as_ref().unwrap().playing);
    assert_eq!(music.active_line, Some(1));
    music.playback.as_mut().unwrap().controls.seek = false;
    music.on_action(
        Action::SetProgress {
            key: "seek".into(),
            basis_points: 10_000,
        },
        now,
    );
    assert!(receiver.try_recv().is_err());
}
