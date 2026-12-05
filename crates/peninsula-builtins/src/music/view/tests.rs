use super::*;

#[test]
fn capsule_keeps_full_lyric_with_adjacent_notes_and_playback_icon() {
    let lyric = "这是一句很长的歌词，需要完整显示而不是省略".repeat(8);
    for playing in [true, false] {
        let node = capsule(&lyric, true, playing, Some(0.7));
        let Node::Capsule(capsule) = node.kind else {
            panic!("expected capsule")
        };
        assert_eq!(capsule.layout.width, Size::Fill(1.0));
        assert_eq!(capsule.layout.content_align, Align::Center);
        assert!(matches!(&capsule.leading.kind, Node::Icon { name, .. }
            if name == if playing { "equalizer-playing" } else { "equalizer" }));
        assert_eq!(
            capsule.leading.style.normal.foreground,
            Some(ColorSpec::Accent)
        );
        assert!(matches!(&capsule.content.kind, Node::Text { text, .. }
            if text == &format!("♪{lyric}♪")));
    }
}

#[test]
fn synced_widget_lyric_stays_on_a_single_line_with_a_large_width_limit() {
    let lyric = "A long lyric that needs several lines in a narrow widget. ".repeat(5);
    let result = Some(Ok(Some(std::sync::Arc::new(Lyrics::Synced(vec![
        super::super::lyrics::Line {
            at: 0.0,
            text: lyric.clone(),
        },
    ])))));
    let (node, _) = lyric_row(result.as_ref(), Some(0));
    let Node::Text { text, text_style } = node.kind else {
        panic!("expected lyric")
    };
    assert_eq!(text, lyric);
    assert!(!text_style.wrap);
    assert_eq!(super::super::widget_bounds().max[0], Some(4096.0));
    assert!(super::super::widget_bounds().fit_width);
    assert_eq!(node.size.height, Size::Auto);
}
