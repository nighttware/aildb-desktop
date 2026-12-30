//! The two palettes and the fonts of the window: every text is read on
//! what is under it, and the fonts are those of the executable.

use aildb_desktop::glow;
use aildb_desktop::theme::{self, DARK, LIGHT, Tokens};
use iced::Color;

/// The contrast of two colors, as WCAG 2 defines it.
fn contrast(a: Color, b: Color) -> f32 {
    let luminance = |c: Color| {
        let [r, g, b, _] = c.into_linear();
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn a_text_is_read_on_what_is_under_it_in_both_palettes() {
    for (name, t) in [("dark", DARK), ("light", LIGHT)] {
        let Tokens {
            canvas,
            sidebar,
            surface,
            surface_alt,
            surface_hover,
            ..
        } = t;
        let mut pairs = vec![
            ("the text of the accent", t.accent_text, t.accent),
            ("the text of the accent held", t.accent_text, t.accent_hover),
            ("a text on what is chosen", t.text, surface_hover),
            (
                "a second text on what is chosen",
                t.text_secondary,
                surface_hover,
            ),
            ("a text on a marked row", t.text, t.accent_soft),
            (
                "the number of a marked row",
                t.text_secondary,
                t.accent_soft,
            ),
            ("a button that is on", t.accent, t.accent_soft),
        ];
        for under in [canvas, sidebar, surface, surface_alt] {
            pairs.push(("a text", t.text, under));
            pairs.push(("a second text", t.text_secondary, under));
            pairs.push(("a muted text", t.text_muted, under));
            pairs.push(("the accent", t.accent, under));
        }
        for under in [canvas, surface] {
            pairs.push(("a success", t.success, under));
            pairs.push(("a failure", t.danger, under));
        }
        for (what, over, under) in pairs {
            let found = contrast(over, under);
            assert!(found >= 4.5, "{name}: {what} is {found:.2} to 1");
        }
    }
}

/// The letters that a light passes over change their color, and are read
/// at every step of it, on each ground that such a word is on: the bar
/// at the top and the feed, the sidebar, and the switch of the palette
/// with the pointer on it.
#[test]
fn a_text_is_read_while_a_light_passes_over_it() {
    for (name, t) in [("dark", DARK), ("light", LIGHT)] {
        // the light is seen: its middle is no color the word rests in
        assert_eq!(glow::light(0.5, 0.5), (1.0, 1.0));
        assert_eq!(glow::color(&t, 0.5, 0.5), t.glow);
        assert_ne!(t.glow, t.text_secondary);
        for (what, under) in [
            ("the canvas", t.canvas),
            ("the sidebar", t.sidebar),
            ("a surface", t.surface),
            ("the switch", t.surface_hover),
        ] {
            for step in 0..=400 {
                let color = glow::color(&t, 0.5, step as f32 / 400.0);
                let found = contrast(color, under);
                assert!(
                    found >= 4.5,
                    "{name}: {found:.2} to 1 on {what} at step {step}"
                );
            }
        }
    }
}

#[test]
fn the_fonts_are_those_of_the_executable() {
    let settings = theme::settings();
    assert_eq!(settings.default_font, theme::SANS);
    assert_eq!(settings.fonts.len(), 3);
    for font in &settings.fonts {
        // a file of TrueType, whole
        assert!(font.starts_with(&[0, 1, 0, 0]));
        assert!(font.len() > 100_000);
    }
}
