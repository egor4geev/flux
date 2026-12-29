use gpui::{Hsla, Rgba};

use crate::model::markdown::TextColor;
use crate::theme::UiColors;

/// Minimum WCAG contrast ratio for colored Markdown text against its surface (slightly above 4.6
/// to absorb rounding and subtle surface blends).
const MIN_CONTRAST: f32 = 4.65;

impl TextColor {
    /// All six semantic color roles in display order.
    pub const ALL: [Self; 6] = [
        Self::Green,
        Self::Red,
        Self::Orange,
        Self::Blue,
        Self::Violet,
        Self::Gray,
    ];

    /// Parses a lowercase color role name (`green`, `red`, `orange`, `blue`, `violet`, `gray`).
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "green" => Some(Self::Green),
            "red" => Some(Self::Red),
            "orange" => Some(Self::Orange),
            "blue" => Some(Self::Blue),
            "violet" => Some(Self::Violet),
            "gray" => Some(Self::Gray),
            _ => None,
        }
    }

    /// Resolves this semantic role to a theme color targeting `MIN_CONTRAST`
    /// against `background` (usually `ui.editor`, or a callout/marker blended surface).
    pub fn resolve(self, ui: UiColors, background: Hsla) -> Hsla {
        let base = match self {
            Self::Green => ui.success,
            Self::Red => ui.error,
            Self::Orange => ui.warning,
            Self::Blue => ui.info,
            Self::Violet => ui.violet,
            Self::Gray => ui.text_muted,
        };
        ensure_contrast(base, background, MIN_CONTRAST)
    }

    /// The marker pen highlight tint (`==…==`), derived from the theme's `search_match` token so it
    /// adapts to every palette and third-party theme while keeping foreground text readable.
    pub fn marker_background(ui: UiColors) -> Hsla {
        let is_light = relative_luminance(ui.editor) > 0.5;
        let alpha = if is_light { 0.34 } else { 0.28 };
        UiColors::tint(ui.search_match, alpha)
    }

    /// The subtle card fill of a callout with this role color, blended over `ui.editor`.
    pub fn callout_background(self, ui: UiColors) -> Hsla {
        let accent = self.resolve(ui, ui.editor);
        ui.editor.blend(UiColors::tint(accent, 0.08))
    }

    /// The border color of a callout card with this role color.
    pub fn callout_border(self, ui: UiColors) -> Hsla {
        let accent = self.resolve(ui, ui.editor);
        UiColors::tint(accent, 0.24)
    }
}

/// Adjusts `color`'s lightness (preserving hue and saturation) if its WCAG contrast against
/// `background` is below `min`. Already-contrasting tokens are returned untouched.
fn ensure_contrast(color: Hsla, background: Hsla, min: f32) -> Hsla {
    let opaque_bg = Hsla {
        a: 1.,
        ..background
    };
    let candidate = Hsla { a: 1., ..color };
    if contrast_ratio(opaque_bg.blend(color), opaque_bg) >= min {
        return color;
    }
    // On a midtone background even white can fail. Pick the end with more contrast.
    let darken = contrast_ratio(Hsla { l: 0., ..candidate }, opaque_bg)
        > contrast_ratio(Hsla { l: 1., ..candidate }, opaque_bg);
    let (mut low, mut high) = if darken {
        (0.0_f32, candidate.l)
    } else {
        (candidate.l, 1.0_f32)
    };
    let mut best = Hsla {
        l: if darken { 0.0 } else { 1.0 },
        ..candidate
    };
    for _ in 0..18 {
        let mid = (low + high) * 0.5;
        let probe = Hsla {
            l: mid,
            ..candidate
        };
        if contrast_ratio(probe, opaque_bg) >= min {
            best = probe;
            if darken {
                low = mid;
            } else {
                high = mid;
            }
        } else if darken {
            high = mid;
        } else {
            low = mid;
        }
    }
    best
}

/// WCAG 2.1 relative luminance of an opaque color.
fn relative_luminance(color: Hsla) -> f32 {
    let color = Rgba::from(Hsla { a: 1., ..color });
    let linear = |value: f32| match value <= 0.03928 {
        true => value / 12.92,
        false => ((value + 0.055) / 1.055).powf(2.4),
    };
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
}

/// WCAG 2.1 contrast ratio between two opaque colors (1.0 to 21.0).
fn contrast_ratio(one: Hsla, other: Hsla) -> f32 {
    let (one, other) = (relative_luminance(one), relative_luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::markdown::CalloutKind;
    use crate::model::theme::Theme;

    const EIGHT_THEMES: [&str; 8] = [
        include_str!("../../../../../../plugins/themes/themes/native-light.toml"),
        include_str!("../../../../../../plugins/themes/themes/native-dark.toml"),
        include_str!("../../../../../../plugins/graphite/themes/graphite-light.toml"),
        include_str!("../../../../../../plugins/graphite/themes/graphite-dark.toml"),
        include_str!("../../../../../../plugins/carbon/themes/carbon-light.toml"),
        include_str!("../../../../../../plugins/carbon/themes/carbon-dark.toml"),
        include_str!("../../../../../../plugins/warm-gray/themes/warm-gray-light.toml"),
        include_str!("../../../../../../plugins/warm-gray/themes/warm-gray-dark.toml"),
    ];

    fn load_theme(toml: &str) -> Theme {
        crate::model::theme::parse_theme(toml).unwrap()
    }

    #[test]
    fn midtones_get_the_best_attainable_contrast_even_with_a_translucent_token() {
        for gray in [0.35, 0.46, 0.52, 0.7] {
            let bg = gpui::hsla(0., 0., gray, 1.);
            let fg = ensure_contrast(gpui::hsla(0., 0., 0.6, 0.3), bg, MIN_CONTRAST);
            let best = contrast_ratio(gpui::black(), bg).max(contrast_ratio(gpui::white(), bg));
            assert!(contrast_ratio(bg.blend(fg), bg) + 0.0001 >= MIN_CONTRAST.min(best));
        }
    }

    #[test]
    fn parses_only_the_six_lowercase_roles() {
        assert_eq!(TextColor::parse("green"), Some(TextColor::Green));
        assert_eq!(TextColor::parse("red"), Some(TextColor::Red));
        assert_eq!(TextColor::parse("orange"), Some(TextColor::Orange));
        assert_eq!(TextColor::parse("blue"), Some(TextColor::Blue));
        assert_eq!(TextColor::parse("violet"), Some(TextColor::Violet));
        assert_eq!(TextColor::parse("gray"), Some(TextColor::Gray));
        assert_eq!(TextColor::parse("Green"), None);
        assert_eq!(TextColor::parse("yellow"), None);
        assert_eq!(TextColor::parse(""), None);
    }

    #[test]
    fn all_six_colors_marker_and_callouts_meet_contrast_4_6_on_all_eight_themes() {
        let mut themes: Vec<Theme> = EIGHT_THEMES.iter().map(|t| load_theme(t)).collect();
        themes.push(Theme::flux_day());
        themes.push(Theme::flux_night());

        for theme in &themes {
            let ui = theme.ui;
            let editor = Hsla { a: 1., ..ui.editor };
            let marker_surface = editor.blend(TextColor::marker_background(ui));

            // Regular foreground text on marker background.
            let marker_fg = contrast_ratio(ui.foreground, marker_surface);
            assert!(
                marker_fg >= 4.6,
                "{}: foreground on marker = {marker_fg:.2}",
                theme.name
            );

            // All 6 semantic colors on editor and on marker background.
            for role in TextColor::ALL {
                let on_editor = role.resolve(ui, editor);
                let ratio = contrast_ratio(on_editor, editor);
                assert!(
                    ratio >= 4.6,
                    "{}: {role:?} on editor = {ratio:.2}",
                    theme.name
                );

                let on_marker = role.resolve(ui, marker_surface);
                let ratio_marker = contrast_ratio(on_marker, marker_surface);
                assert!(
                    ratio_marker >= 4.6,
                    "{}: {role:?} on marker = {ratio_marker:.2}",
                    theme.name
                );
            }

            // All 5 callouts: foreground text and icon/accent color on callout card background.
            for kind in [
                CalloutKind::Note,
                CalloutKind::Tip,
                CalloutKind::Important,
                CalloutKind::Warning,
                CalloutKind::Caution,
            ] {
                let role = kind.color();
                let card_bg = editor.blend(UiColors::tint(role.resolve(ui, editor), 0.08));
                let fg_ratio = contrast_ratio(ui.foreground, card_bg);
                assert!(
                    fg_ratio >= 4.6,
                    "{}: {kind:?} foreground on card = {fg_ratio:.2}",
                    theme.name
                );
                let accent_ratio = contrast_ratio(role.resolve(ui, card_bg), card_bg);
                assert!(
                    accent_ratio >= 4.6,
                    "{}: {kind:?} accent on card = {accent_ratio:.2}",
                    theme.name
                );
            }
        }
    }
}
