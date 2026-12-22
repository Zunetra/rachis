//! Rachis colours. Each one is written once, here, so the tour stays in step.
//!
//! Chosen to avoid the colours the other Zunetra tools use: green (culm,
//! ipile, the portfolio), gold (culm's grain), orange and cyan (bitweave).
//! With truecolour, every text colour clears WCAG AA (4.5:1) on the surfaces
//! it sits on, which the tests check.

use ratatui::style::Color;

/// Which terminal background the colours are picked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Dark terminal background. The default.
    Dark,
    /// Light terminal background, from `RACHIS_THEME=light`.
    Light,
}

/// The colours the tour draws with, for one terminal background.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    /// Spine and body text.
    pub ink: Color,
    /// Labels, headings, the selected crate and focus.
    pub accent: Color,
    /// Text of the grains that hang from the spine.
    pub grain_text: Color,
    /// Fill behind a grain. `Reset` keeps the terminal's own background.
    pub grain_fill: Color,
    /// Muted text such as hints, numbers and the page count.
    pub muted: Color,
    /// Background of popups: help and the quit box.
    pub surface: Color,
    /// Background of the selected row in the sidebar.
    pub active_bg: Color,
    /// Background of code samples.
    pub code_bg: Color,
    /// Text on a selected button, which sits on the accent colour.
    pub on_accent: Color,
    /// What the screen fades to behind a popup.
    pub backdrop: Color,
}

impl Palette {
    /// The palette for `mode`, using truecolour when the terminal says it has it.
    pub fn new(mode: Mode, truecolour: bool) -> Self {
        match (mode, truecolour) {
            (Mode::Dark, true) => Self {
                ink: rgb(0xe2, 0xe8, 0xf0),
                accent: rgb(0xa5, 0xb4, 0xfc),
                grain_text: rgb(0xf3, 0xe7, 0xc9),
                grain_fill: Color::Reset,
                muted: rgb(0x9a, 0xa8, 0xb4),
                surface: rgb(0x11, 0x18, 0x27),
                active_bg: rgb(0x24, 0x30, 0x47),
                code_bg: rgb(0x0b, 0x12, 0x20),
                on_accent: rgb(0x11, 0x18, 0x27),
                backdrop: rgb(0x4b, 0x55, 0x63),
            },
            (Mode::Light, true) => Self {
                ink: rgb(0x1e, 0x29, 0x3b),
                accent: rgb(0x4f, 0x46, 0xe5),
                grain_text: rgb(0x1e, 0x29, 0x3b),
                grain_fill: rgb(0xf3, 0xe7, 0xc9),
                muted: rgb(0x4b, 0x55, 0x63),
                surface: rgb(0xff, 0xff, 0xff),
                active_bg: rgb(0xe0, 0xe7, 0xff),
                code_bg: rgb(0xf1, 0xf5, 0xf9),
                on_accent: rgb(0xff, 0xff, 0xff),
                backdrop: rgb(0x9c, 0xa3, 0xaf),
            },
            (Mode::Dark, false) => Self {
                ink: Color::White,
                accent: Color::LightBlue,
                grain_text: Color::Yellow,
                grain_fill: Color::Reset,
                muted: Color::DarkGray,
                surface: Color::Black,
                active_bg: Color::DarkGray,
                code_bg: Color::Black,
                on_accent: Color::Black,
                backdrop: Color::DarkGray,
            },
            (Mode::Light, false) => Self {
                ink: Color::Black,
                accent: Color::Blue,
                grain_text: Color::Black,
                grain_fill: Color::Yellow,
                muted: Color::DarkGray,
                surface: Color::White,
                active_bg: Color::Gray,
                code_bg: Color::Gray,
                on_accent: Color::White,
                backdrop: Color::Gray,
            },
        }
    }
}

/// Reads `RACHIS_THEME`: `light` picks the light palette, anything else the dark.
pub fn mode_from_env(value: Option<&str>) -> Mode {
    match value.map(str::trim) {
        Some(v) if v.eq_ignore_ascii_case("light") => Mode::Light,
        _ => Mode::Dark,
    }
}

/// True when `COLORTERM` says the terminal draws 24-bit colour.
pub fn truecolour_from_env(value: Option<&str>) -> bool {
    matches!(value.map(str::trim), Some("truecolor") | Some("24bit"))
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG relative luminance of an sRGB colour.
    fn luminance(color: Color) -> f64 {
        let Color::Rgb(r, g, b) = color else {
            panic!("contrast is only checked for truecolour: {color:?}");
        };
        let linear = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
    }

    fn contrast(a: Color, b: Color) -> f64 {
        let (la, lb) = (luminance(a), luminance(b));
        let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn theme_defaults_to_dark_and_accepts_light() {
        assert_eq!(mode_from_env(None), Mode::Dark);
        assert_eq!(mode_from_env(Some("dark")), Mode::Dark);
        assert_eq!(mode_from_env(Some(" Light ")), Mode::Light);
    }

    #[test]
    fn truecolour_needs_the_terminal_to_say_so() {
        assert!(truecolour_from_env(Some("truecolor")));
        assert!(truecolour_from_env(Some("24bit")));
        assert!(!truecolour_from_env(Some("256")));
        assert!(!truecolour_from_env(None));
    }

    #[test]
    fn truecolour_palette_uses_the_documented_hex_values() {
        let light = Palette::new(Mode::Light, true);
        assert_eq!(light.accent, Color::Rgb(0x4f, 0x46, 0xe5));
        assert_eq!(light.grain_fill, Color::Rgb(0xf3, 0xe7, 0xc9));
        let dark = Palette::new(Mode::Dark, true);
        assert_eq!(dark.accent, Color::Rgb(0xa5, 0xb4, 0xfc));
        assert_eq!(dark.grain_fill, Color::Reset);
    }

    #[test]
    fn every_text_colour_clears_aa_on_its_surface() {
        for palette in [Palette::new(Mode::Dark, true), Palette::new(Mode::Light, true)] {
            for (text, surface) in [
                (palette.ink, palette.surface),
                (palette.accent, palette.surface),
                (palette.muted, palette.surface),
                (palette.ink, palette.active_bg),
                (palette.accent, palette.active_bg),
                (palette.ink, palette.code_bg),
                (palette.on_accent, palette.accent),
                (palette.grain_text, palette.grain_fill),
            ] {
                if matches!(surface, Color::Reset) {
                    continue;
                }
                let ratio = contrast(text, surface);
                assert!(ratio >= 4.5, "{text:?} on {surface:?} is only {ratio:.2}:1");
            }
        }
    }
}
