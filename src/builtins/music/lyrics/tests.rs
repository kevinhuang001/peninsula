use super::*;

#[test]
fn lrc_honors_offsets_repeated_tags_and_explicit_gaps() {
    let lyrics =
        parse("\u{feff}[ar:Artist]\n[00:01.0][00:04.05]你好\n[00:02,50]\n[offset:+250]").unwrap();
    assert_eq!(lyrics.current_index(1.24), None);
    assert_eq!(
        lyrics.current_line(lyrics.current_index(1.25)),
        Some("你好")
    );
    assert_eq!(lyrics.current_line(lyrics.current_index(2.75)), None);
    assert_eq!(
        lyrics.current_line(lyrics.current_index(4.30)),
        Some("你好")
    );
}

#[test]
fn static_lyrics_never_claim_a_current_line() {
    let lyrics = parse("[ti:Song Title]\nFirst line\n\n第二句").unwrap();
    assert_eq!(
        lyrics,
        Lyrics::Plain(vec!["First line".into(), "第二句".into()])
    );
    assert_eq!(lyrics.current_index(30.0), None);
    assert_eq!(parse("[ar:Artist]\n[00:12.34]"), None);
}

#[test]
fn rejects_other_artists_and_song_versions() {
    let track = Track {
        title: "月光".into(),
        artist: "甲、乙".into(),
        album: String::new(),
        duration: Some(195.0),
        file: None,
    };
    assert_eq!(
        match_score(&track, "月光", "乙、甲", Some(196.0)),
        Some(1.0)
    );
    assert_eq!(match_score(&track, "月光", "丙", Some(195.0)), None);
    assert_eq!(
        match_score(&track, "月光 (Live)", "甲、乙", Some(195.0)),
        None
    );
    assert_eq!(match_score(&track, "月光", "甲、乙", Some(212.0)), None);
}
