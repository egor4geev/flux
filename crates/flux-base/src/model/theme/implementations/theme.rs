use std::sync::OnceLock;

use flux_syntax::Highlight;
use gpui::{App, Global};

use crate::api::Appearance;
use crate::model::theme::{
    FLUX_DAY_FILE, FLUX_NIGHT_FILE, NATIVE_DARK_FILE, NATIVE_LIGHT_FILE, SyntaxStyle, Theme,
    UiColors, parse_base,
};

impl Global for Theme {}

impl Theme {
    pub fn get(cx: &App) -> &Theme {
        cx.global::<Theme>()
    }

    pub fn ui(cx: &App) -> UiColors {
        Self::get(cx).ui
    }

    /// Scope names in order, for `flux_syntax::HighlightMap`; the index in this list is the
    /// [`Highlight`].
    pub fn syntax_scopes(&self) -> Vec<&str> {
        self.syntax
            .iter()
            .map(|(scope, _)| scope.as_str())
            .collect()
    }

    pub fn syntax_style(&self, highlight: Highlight) -> Option<SyntaxStyle> {
        self.syntax.get(highlight.0).map(|(_, style)| *style)
    }

    /// The default theme of this appearance, Native Dark or Native Light, and the fallback when the
    /// chosen one is gone: the bundled plugin's file, read once.
    pub fn native(appearance: Appearance) -> Self {
        static DARK: OnceLock<Theme> = OnceLock::new();
        static LIGHT: OnceLock<Theme> = OnceLock::new();
        let (theme, file) = match appearance {
            Appearance::Dark => (&DARK, NATIVE_DARK_FILE),
            Appearance::Light => (&LIGHT, NATIVE_LIGHT_FILE),
        };
        theme
            .get_or_init(|| parse_base(file).expect("the bundled Native is a complete theme"))
            .clone()
    }

    /// The dark theme "Flux Night", the base of dark themes: the bundled plugin's file
    /// (`plugins/themes/themes/flux-night.toml`), read once.
    pub fn flux_night() -> Self {
        static NIGHT: OnceLock<Theme> = OnceLock::new();
        NIGHT
            .get_or_init(|| {
                parse_base(FLUX_NIGHT_FILE).expect("the bundled Flux Night is a complete theme")
            })
            .clone()
    }

    /// The light theme "Flux Day", the base of light themes: the bundled plugin's file, read once.
    pub fn flux_day() -> Self {
        static DAY: OnceLock<Theme> = OnceLock::new();
        DAY.get_or_init(|| {
            parse_base(FLUX_DAY_FILE).expect("the bundled Flux Day is a complete theme")
        })
        .clone()
    }

    /// The base of a theme of this appearance: what a theme file doesn't name comes from it.
    pub fn base(appearance: Appearance) -> Self {
        match appearance {
            Appearance::Dark => Self::flux_night(),
            Appearance::Light => Self::flux_day(),
        }
    }

    /// The style of a highlight scope by name, falling back along the dots as highlighting does
    /// (`function.method` → `function`): a theme's preview of code.
    pub fn style_for(&self, scope: &str) -> Option<SyntaxStyle> {
        let mut name = scope;
        loop {
            if let Some((_, style)) = self.syntax.iter().find(|(known, _)| known == name) {
                return Some(*style);
            }
            name = name.rsplit_once('.')?.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::theme::{UI_TOKENS, with_surfaces_for};
    use crate::settings;
    use flux_syntax::{HighlightMap, languages};
    use gpui::Hsla;

    /// Flat (part 10.4) makes the glass opaque: the frame in its own color, the islands laid over
    /// it, no glow; Islands keeps the theme as it is, and popovers keep theirs in both looks.
    #[test]
    fn flat_surfaces_are_opaque() {
        use settings::UiStyle;
        let native = [Appearance::Dark, Appearance::Light].map(Theme::native);
        for theme in [Theme::flux_night(), Theme::flux_day()]
            .into_iter()
            .chain(native)
        {
            assert_eq!(with_surfaces_for(UiStyle::Islands, theme.clone()), theme);
            let flat = with_surfaces_for(UiStyle::Flat, theme.clone());
            assert_eq!(flat.ui.frame.a, 1.);
            assert_eq!(flat.ui.island.a, 1.);
            assert_eq!(flat.ui.frame_glow.a, 0.);
            assert_eq!(flat.ui.elevated, theme.ui.elevated);
            assert_eq!(flat.syntax, theme.syntax);
            // The island is its own color over the frame: closer to the island than to the frame.
            let distance = |a: Hsla, b: Hsla| (a.l - b.l).abs();
            assert!(
                distance(flat.ui.island, theme.ui.island) < distance(flat.ui.island, flat.ui.frame)
            );
        }
    }

    /// Every capture of every language resolves to a scope of both bundled themes: its own or a
    /// more general one, by falling back along the dots. `none` (an internal one in markdown) is
    /// left uncolored.
    #[test]
    fn bundled_themes_cover_every_capture() {
        flux_syntax::standard::register();
        for theme in [Theme::flux_night(), Theme::flux_day()] {
            let scopes = theme.syntax_scopes();
            for language in languages()
                .into_iter()
                .filter(|language| language.owner() == flux_syntax::standard::OWNER)
            {
                let map = HighlightMap::new(&language, &scopes);
                for (i, name) in language.capture_names().iter().enumerate() {
                    let highlight = map.get(i as u32);
                    if *name == "none" {
                        assert_eq!(highlight, None, "{}: {}", theme.name, language.name());
                    } else {
                        let found = highlight.is_some();
                        assert!(found, "{}: {}: @{name}", theme.name, language.name());
                    }
                }
            }
        }
    }

    #[test]
    fn scopes_are_unique_and_styles_line_up() {
        let theme = Theme::flux_night();
        let scopes = theme.syntax_scopes();
        let mut sorted = scopes.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), scopes.len());
        let title = scopes.iter().position(|s| *s == "text.title").unwrap();
        assert!(theme.syntax_style(Highlight(title)).unwrap().bold);
        assert_eq!(theme.syntax_style(Highlight(scopes.len())), None);
    }

    #[test]
    fn styles_fall_back_along_the_dots() {
        let theme = Theme::flux_day();
        assert_eq!(
            theme.style_for("function.method"),
            theme.style_for("function")
        );
        assert!(theme.style_for("no.such.scope").is_none());
        assert!(UI_TOKENS.contains(&"on_accent"));
    }
}
