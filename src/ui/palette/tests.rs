use super::*;

#[test]
fn accent_scale_is_monotonic_and_foregrounds_are_readable() {
    for rgb in [
        [37, 87, 156],
        [109, 69, 160],
        [20, 112, 122],
        [43, 116, 75],
        [167, 85, 31],
        [160, 55, 98],
        [0, 0, 0],
        [255, 255, 255],
        [255, 0, 255],
    ] {
        let scale = AccentScale::new(rgb);
        for index in 0..10 {
            let a = scale.at(index);
            let b = scale.at(index + 1);
            assert!(
                rgb_to_oklab([a.r(), a.g(), a.b()])[0] > rgb_to_oklab([b.r(), b.g(), b.b()])[0],
                "{rgb:?}, shade {index}"
            );
        }
        let token = ThemeTokens::new(rgb);
        assert!(contrast(token.accent, token.on_accent) >= 4.5);
        assert!(contrast(token.accent_subtle, token.on_accent_subtle) >= 4.5);
    }
}

#[test]
fn text_roles_remain_readable_on_dark_surfaces() {
    let text = TextPalette::DEFAULT;
    for background in [SURFACE_DARK, SURFACE_VARIANT, INPUT_BACKGROUND] {
        for foreground in [
            text.primary,
            text.secondary,
            text.muted,
            text.disabled,
            text.placeholder,
            text.success,
            text.warning,
            text.danger,
            text.info,
            text.cyan,
            text.violet,
        ] {
            assert!(
                contrast(foreground, background) >= 4.5,
                "{foreground:?} on {background:?}"
            );
        }
    }
    assert!(contrast(text.primary, SURFACE_DARK) > contrast(text.secondary, SURFACE_DARK));
    assert!(contrast(text.secondary, SURFACE_DARK) > contrast(text.muted, SURFACE_DARK));
}

#[test]
fn custom_text_changes_only_when_contrast_is_low() {
    let primary = TextPalette::DEFAULT.primary;
    assert_eq!(
        ensure_text_contrast(primary, SURFACE_DARK, primary),
        primary
    );
    assert!(
        contrast(
            ensure_text_contrast(SURFACE_DARK, SURFACE_DARK, primary),
            SURFACE_DARK
        ) >= 7.0
    );
}

#[test]
fn capsule_text_presets_have_strong_contrast_on_dark_surfaces() {
    assert_eq!(CAPSULE_TEXT_PRESETS[0].1, None);
    for (name, value) in CAPSULE_TEXT_PRESETS {
        let [r, g, b] = value.unwrap_or([255, 255, 255]);
        let color = Color32::from_rgb(r, g, b);
        for background in [SURFACE_DARK, SURFACE_VARIANT] {
            assert!(
                contrast(color, background) >= 7.0,
                "{name} ({r}, {g}, {b}) is not readable on {background:?}"
            );
        }
    }
}

#[test]
fn small_accent_text_is_readable_for_extreme_seeds() {
    for r in [0, 128, 255] {
        for g in [0, 128, 255] {
            for b in [0, 128, 255] {
                let color = readable_accent(Color32::from_rgb(r, g, b));
                assert_eq!(color.a(), 255);
                assert!(contrast(color, SURFACE_VARIANT) >= 7.0);
            }
        }
    }
}
