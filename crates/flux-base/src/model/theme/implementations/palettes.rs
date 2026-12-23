//! The palettes of Flux: which there are, whose a theme is, choosing one.

use gpui::App;

use crate::api::Appearance;
use crate::model::theme::{FLUX_DAY, FLUX_NIGHT, Palette, Theme, Themes, apply, available};
use crate::settings;

/// The default dark theme, and the fallback when the chosen one is gone.
pub const NATIVE_DARK: &str = "Native Dark";

/// The default light theme.
pub const NATIVE_LIGHT: &str = "Native Light";

/// The palettes, in the order they are offered; the first is the default. Their themes are files of
/// the bundled plugin `flux.themes`.
pub const PALETTES: [Palette; 4] = [
    Palette {
        name: "Native",
        light: NATIVE_LIGHT,
        dark: NATIVE_DARK,
    },
    Palette {
        name: "Graphite",
        light: "Graphite Light",
        dark: "Graphite Dark",
    },
    Palette {
        name: "Carbon",
        light: "Carbon Light",
        dark: "Carbon Dark",
    },
    Palette {
        name: "Warm Gray",
        light: "Warm Gray Light",
        dark: "Warm Gray Dark",
    },
];

impl Palette {
    /// The name of its theme of this appearance.
    pub fn theme(&self, appearance: Appearance) -> &'static str {
        match appearance {
            Appearance::Light => self.light,
            Appearance::Dark => self.dark,
        }
    }
}

/// The palette the theme named `theme` belongs to; `None` — a theme of its own (Flux Night, a
/// plugin's).
pub fn palette_of(theme: &str) -> Option<&'static Palette> {
    PALETTES
        .iter()
        .find(|palette| palette.light == theme || palette.dark == theme)
}

/// Chooses a palette: the pair changes, the mode stays — light, dark, or as the system. Saved and
/// shown at once.
pub fn select_palette(palette: &Palette, cx: &mut App) {
    // What is chosen, not what a preview shows for a moment.
    cx.default_global::<Themes>().preview = None;
    apply(cx);
    let shown = Theme::get(cx).appearance;
    settings::update_appearance(cx, |appearance| choose(appearance, palette, shown));
    apply(cx);
}

/// The title bar's sun and moon: the light theme of the pair for the dark one, or back. It is a
/// choice of its own: a theme that followed the system stops following it.
pub fn toggle_appearance(cx: &mut App) {
    cx.default_global::<Themes>().preview = None;
    apply(cx);
    let shown = Theme::get(cx);
    let name = shown.name.to_string();
    let appearance = match shown.appearance {
        Appearance::Light => Appearance::Dark,
        Appearance::Dark => Appearance::Light,
    };
    let settings = settings::appearance(cx);
    let paired = match appearance {
        Appearance::Light => settings.light_theme,
        Appearance::Dark => settings.dark_theme,
    };
    let known: Vec<_> = available(cx)
        .into_iter()
        .filter(|theme| theme.appearance == appearance)
        .map(|theme| theme.name.to_string())
        .collect();
    let theme = counterpart(&name, appearance, paired.as_deref(), &known);
    settings::update_appearance(cx, |settings| {
        settings.theme = Some(theme);
        settings.sync_with_os = false;
    });
    apply(cx);
}

/// The theme that goes with `name` in the other `appearance`: of its palette; the one named alike
/// ("Solarized Dark" — "Solarized Light"); the one chosen for that appearance of the system
/// (`paired`); Native. `known` — the themes there are in that appearance.
fn counterpart(
    name: &str,
    appearance: Appearance,
    paired: Option<&str>,
    known: &[String],
) -> String {
    if let Some(palette) = palette_of(name) {
        return palette.theme(appearance).to_string();
    }
    let alike = match (name, appearance) {
        (FLUX_NIGHT, Appearance::Light) => FLUX_DAY.to_string(),
        (FLUX_DAY, Appearance::Dark) => FLUX_NIGHT.to_string(),
        (_, Appearance::Light) => name.replace("Dark", "Light"),
        (_, Appearance::Dark) => name.replace("Light", "Dark"),
    };
    [Some(alike.as_str()), paired]
        .into_iter()
        .flatten()
        .find(|theme| known.iter().any(|known| known == theme))
        .unwrap_or(PALETTES[0].theme(appearance))
        .to_string()
}

/// Puts `palette` into the settings; `shown` — the appearance of the theme chosen until now.
fn choose(appearance: &mut settings::AppearanceSettings, palette: &Palette, shown: Appearance) {
    appearance.light_theme = Some(palette.light.to_string());
    appearance.dark_theme = Some(palette.dark.to_string());
    // Following the system, the theme chosen for a fixed mode takes the palette too: turning
    // Sync with OS off keeps the colors.
    appearance.theme = Some(palette.theme(shown).to_string());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::theme::{FLUX_DAY_FILE, FLUX_NIGHT_FILE, UiColors, contrast, parse_base};
    use gpui::Hsla;

    /// The files of the palettes' themes, as the bundled plugin ships them.
    const FILES: [&str; 8] = [
        include_str!("../../../../../../plugins/themes/themes/native-light.toml"),
        include_str!("../../../../../../plugins/themes/themes/native-dark.toml"),
        include_str!("../../../../../../plugins/themes/themes/graphite-light.toml"),
        include_str!("../../../../../../plugins/themes/themes/graphite-dark.toml"),
        include_str!("../../../../../../plugins/themes/themes/carbon-light.toml"),
        include_str!("../../../../../../plugins/themes/themes/carbon-dark.toml"),
        include_str!("../../../../../../plugins/themes/themes/warm-gray-light.toml"),
        include_str!("../../../../../../plugins/themes/themes/warm-gray-dark.toml"),
    ];

    fn themes() -> Vec<Theme> {
        FILES.map(|file| parse_base(file).unwrap()).into()
    }

    /// What text lies on: an island over the frame (without the desktop behind it), the editor, a
    /// popup.
    fn backgrounds(ui: &UiColors) -> [(&'static str, Hsla); 3] {
        let frame = Hsla { a: 1., ..ui.frame };
        [
            ("island", frame.blend(ui.island)),
            ("editor", ui.editor),
            ("elevated", ui.elevated),
        ]
    }

    #[test]
    fn the_other_appearance_is_the_theme_s_own_pair() {
        let known = |names: &[&str]| {
            names
                .iter()
                .map(|name| name.to_string())
                .collect::<Vec<_>>()
        };
        let light = known(&[
            "Native Light",
            "Graphite Light",
            "Flux Day",
            "Solarized Light",
        ]);
        let to_light = |name, paired| counterpart(name, Appearance::Light, paired, &light);
        assert_eq!(to_light("Graphite Dark", None), "Graphite Light");
        assert_eq!(to_light("Flux Night", None), "Flux Day");
        assert_eq!(
            to_light("Solarized Dark", Some("Flux Day")),
            "Solarized Light"
        );
        // A dark theme alone: the one chosen for the light system, else Native.
        assert_eq!(to_light("Monokai", Some("Flux Day")), "Flux Day");
        assert_eq!(to_light("Monokai", Some("Gone")), "Native Light");
        let dark = known(&["Native Dark", "Flux Night", "Solarized Dark"]);
        let to_dark = |name| counterpart(name, Appearance::Dark, None, &dark);
        assert_eq!(to_dark("Solarized Light"), "Solarized Dark");
        assert_eq!(to_dark("Flux Day"), "Flux Night");
    }

    /// Every theme names every token (`parse_base` refuses one that doesn't), and all have the
    /// same tokens and scopes as the bases: a palette changes colors, nothing else.
    #[test]
    fn the_palettes_are_complete() {
        let keys = |file: &str| {
            let table: toml::Table = file.parse().unwrap();
            ["ui", "syntax", "terminal"].map(|section| {
                let section = table[section].as_table().unwrap();
                let mut keys: Vec<String> = section.keys().cloned().collect();
                keys.sort();
                keys
            })
        };
        assert_eq!(keys(FLUX_NIGHT_FILE), keys(FLUX_DAY_FILE));
        for (file, theme) in FILES.iter().zip(themes()) {
            assert_eq!(keys(file), keys(FLUX_NIGHT_FILE), "{}", theme.name);
            assert_eq!(
                theme.syntax_scopes(),
                Theme::flux_night().syntax_scopes(),
                "{}",
                theme.name
            );
        }
        let names: Vec<_> = themes().iter().map(|theme| theme.name.clone()).collect();
        let listed: Vec<_> = PALETTES
            .iter()
            .flat_map(|palette| [palette.light, palette.dark])
            .collect();
        assert_eq!(names, listed);
        for theme in themes() {
            let palette = palette_of(&theme.name).unwrap();
            assert_eq!(palette.theme(theme.appearance), theme.name.as_ref());
        }
    }

    #[test]
    fn text_reads_on_its_background() {
        for theme in themes() {
            let ui = theme.ui;
            for (place, background) in backgrounds(&ui) {
                for (token, color, least) in [
                    ("foreground", ui.foreground, 4.5),
                    ("text_soft", ui.text_soft, 4.5),
                    ("text_muted", ui.text_muted, 4.5),
                    ("accent_text", ui.accent_text, 4.5),
                    ("dim", ui.dim, 3.),
                    ("success", ui.success, 4.5),
                    ("warning", ui.warning, 4.5),
                    ("error", ui.error, 4.5),
                    ("info", ui.info, 4.5),
                ] {
                    let found = contrast(color, background);
                    assert!(
                        found >= least,
                        "{}: {token} on {place}: {found:.2}",
                        theme.name
                    );
                }
                // The selected row: the accent's text on the soft accent.
                let found = contrast(ui.accent_text, background.blend(ui.accent_soft));
                assert!(
                    found >= 4.5,
                    "{}: selected on {place}: {found:.2}",
                    theme.name
                );
                // The icons of files and folders.
                for color in [
                    ui.blue, ui.indigo, ui.violet, ui.pink, ui.red, ui.orange, ui.amber, ui.lime,
                    ui.green, ui.teal, ui.cyan, ui.folder,
                ] {
                    let found = contrast(color, background);
                    assert!(
                        found >= 3.,
                        "{}: a shade on {place}: {found:.2}",
                        theme.name
                    );
                }
            }
            for (scope, style) in &theme.syntax {
                let found = contrast(style.color, ui.editor);
                assert!(found >= 4.5, "{}: {scope}: {found:.2}", theme.name);
            }
        }
    }

    #[test]
    fn choosing_a_palette_keeps_the_mode() {
        let graphite = palette_of("Graphite Dark").unwrap();
        for sync in [false, true] {
            for shown in [Appearance::Light, Appearance::Dark] {
                let mut appearance = settings::AppearanceSettings {
                    sync_with_os: sync,
                    ..Default::default()
                };
                choose(&mut appearance, graphite, shown);
                assert_eq!(appearance.sync_with_os, sync);
                assert_eq!(appearance.theme.as_deref(), Some(graphite.theme(shown)));
                assert_eq!(appearance.light_theme.as_deref(), Some("Graphite Light"));
                assert_eq!(appearance.dark_theme.as_deref(), Some("Graphite Dark"));
            }
        }
        assert_eq!(palette_of("Flux Night"), None);
        assert_eq!(palette_of("Solarized Dark"), None);
    }
}
