//! The palettes of Flux: which there are, whose a theme is, choosing one.

use gpui::App;

use crate::api::Appearance;
use crate::model::theme::implementations::theme_choice::named_appearance;
use crate::model::theme::{
    FLUX_DAY, FLUX_NIGHT, Palette, Theme, Themes, apply, available, by_name, chosen, same_theme,
    select_for,
};
use crate::settings;

/// The default dark theme, and the fallback when the chosen one is gone.
pub const NATIVE_DARK: &str = "Native Dark";

/// The default light theme.
pub const NATIVE_LIGHT: &str = "Native Light";

/// The palettes, in the order they are offered; the first is the default. Their themes are files of
/// the bundled plugins: Native's of `flux.themes`, which is always there, the others' each of a plugin
/// of its own (`flux.graphite`, `flux.carbon`, `flux.warm-gray`), which may be off.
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

/// The title bar's sun and moon: the light theme of the pair for the dark one, or back.
pub fn toggle_appearance(cx: &mut App) {
    cx.default_global::<Themes>().preview = None;
    apply(cx);
    let other = match Theme::get(cx).appearance {
        Appearance::Light => Appearance::Dark,
        Appearance::Dark => Appearance::Light,
    };
    fix_appearance(other, cx);
}

/// Always light or always dark (Settings → Appearance, the title bar): the theme shown, or the one
/// that goes with it. It is a choice of its own: a theme that followed the system stops following
/// it. While Native stands in for a theme whose plugin is off, the choice moves within that theme's
/// pair: the plugin back on, its colors are back.
pub fn fix_appearance(appearance: Appearance, cx: &mut App) {
    cx.default_global::<Themes>().preview = None;
    apply(cx);
    let shown = Theme::get(cx);
    let chosen = chosen(cx);
    let gone =
        by_name(&chosen, cx).is_none() && named_appearance(&chosen) == Some(shown.appearance);
    let name = match gone {
        true => chosen.to_string(),
        false => shown.name.to_string(),
    };
    if shown.appearance == appearance {
        settings::update_appearance(cx, |settings| {
            settings.theme = Some(name);
            settings.sync_with_os = false;
        });
        apply(cx);
        return;
    }
    let settings = settings::appearance(cx);
    let paired = match appearance {
        Appearance::Light => settings.light_theme,
        Appearance::Dark => settings.dark_theme,
    };
    let mut known: Vec<_> = available(cx)
        .into_iter()
        .filter(|theme| theme.appearance == appearance)
        .map(|theme| theme.name.to_string())
        .collect();
    if gone {
        known.push(alike(&name, appearance));
    }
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
    let alike = alike(name, appearance);
    [Some(alike.as_str()), paired]
        .into_iter()
        .flatten()
        .find(|theme| *theme != name && known.iter().any(|known| known == theme))
        .unwrap_or(PALETTES[0].theme(appearance))
        .to_string()
}

/// The name the theme named `name` would have in the other `appearance`.
fn alike(name: &str, appearance: Appearance) -> String {
    match (name, appearance) {
        (FLUX_NIGHT, Appearance::Light) => FLUX_DAY.to_string(),
        (FLUX_DAY, Appearance::Dark) => FLUX_NIGHT.to_string(),
        (_, Appearance::Light) => name.replace("Dark", "Light"),
        (_, Appearance::Dark) => name.replace("Light", "Dark"),
    }
}

/// Chooses the theme `name` of `appearance` while Flux follows the system: the one that goes with
/// it takes the other appearance, unless a light and a dark theme were chosen apart.
pub fn select_with_pair(name: &str, appearance: Appearance, cx: &mut App) {
    let (light, dark) = pair_with(name, cx);
    settings::update_appearance(cx, |settings| {
        settings.light_theme = Some(light);
        settings.dark_theme = Some(dark);
    });
    select_for(appearance, name, cx);
}

/// The light and the dark theme Flux follows the system with, or would if it was told to now.
pub fn followed_pair(cx: &App) -> (String, String) {
    pair_with(&chosen(cx), cx)
}

fn pair_with(theme: &str, cx: &App) -> (String, String) {
    let settings = settings::appearance(cx);
    let themes: Vec<_> = available(cx)
        .into_iter()
        .map(|theme| (theme.name.to_string(), theme.appearance))
        .collect();
    pair_to_follow(
        settings.light_theme.as_deref(),
        settings.dark_theme.as_deref(),
        theme,
        &themes,
    )
}

/// The `chosen` theme with the one that goes with it: following the system starts with the colors
/// there are. A light and a dark theme chosen apart — not the two of one palette — stay. `themes` —
/// the ones there are; a chosen one that is gone for now keeps its name and the name of its pair.
fn pair_to_follow(
    light: Option<&str>,
    dark: Option<&str>,
    chosen: &str,
    themes: &[(String, Appearance)],
) -> (String, String) {
    let light = light.unwrap_or(NATIVE_LIGHT);
    let dark = dark.unwrap_or(NATIVE_DARK);
    if palette_of(light).is_none_or(|palette| palette.light != light || palette.dark != dark) {
        return (light.to_string(), dark.to_string());
    }
    let found = themes.iter().find(|(name, _)| same_theme(name, chosen));
    let (chosen, shown) = match (found, named_appearance(chosen)) {
        (Some((name, appearance)), _) => (name.as_str(), *appearance),
        (None, Some(appearance)) => (chosen, appearance),
        (None, None) => (NATIVE_DARK, Appearance::Dark),
    };
    let theme = |appearance: Appearance| {
        if appearance == shown {
            return chosen.to_string();
        }
        let mut known = themes.to_vec();
        known.retain(|(_, of)| *of == appearance);
        let mut known: Vec<_> = known.into_iter().map(|(name, _)| name).collect();
        if found.is_none() {
            known.push(alike(chosen, appearance));
        }
        counterpart(chosen, appearance, None, &known)
    };
    (theme(Appearance::Light), theme(Appearance::Dark))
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
    use crate::model::theme::implementations::accent::text_backgrounds;
    use crate::model::theme::{FLUX_DAY_FILE, FLUX_NIGHT_FILE, UiColors, contrast, parse_base};
    use gpui::Hsla;

    /// The files of the palettes' themes, as the bundled plugins ship them.
    const FILES: [&str; 8] = [
        include_str!("../../../../../../plugins/themes/themes/native-light.toml"),
        include_str!("../../../../../../plugins/themes/themes/native-dark.toml"),
        include_str!("../../../../../../plugins/graphite/themes/graphite-light.toml"),
        include_str!("../../../../../../plugins/graphite/themes/graphite-dark.toml"),
        include_str!("../../../../../../plugins/carbon/themes/carbon-light.toml"),
        include_str!("../../../../../../plugins/carbon/themes/carbon-dark.toml"),
        include_str!("../../../../../../plugins/warm-gray/themes/warm-gray-light.toml"),
        include_str!("../../../../../../plugins/warm-gray/themes/warm-gray-dark.toml"),
    ];

    fn themes() -> Vec<Theme> {
        FILES.map(|file| parse_base(file).unwrap()).into()
    }

    /// What text lies on, by name.
    fn backgrounds(ui: &UiColors) -> [(&'static str, Hsla); 3] {
        let [island, editor, elevated] = text_backgrounds(ui);
        [
            ("island", island),
            ("editor", editor),
            ("elevated", elevated),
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
    fn following_the_system_starts_with_the_colors_there_are() {
        let themes = [
            ("Native Light", Appearance::Light),
            ("Native Dark", Appearance::Dark),
            ("Graphite Light", Appearance::Light),
            ("Graphite Dark", Appearance::Dark),
            ("Solarized Light", Appearance::Light),
            ("Solarized Dark", Appearance::Dark),
            ("Monokai", Appearance::Dark),
        ]
        .map(|(name, appearance)| (name.to_string(), appearance));
        let pair = |light, dark, chosen| {
            let (light, dark) = pair_to_follow(light, dark, chosen, &themes);
            format!("{light} + {dark}")
        };
        // Nothing chosen for the system yet, or a whole palette: the chosen theme's pair.
        for chosen in ["Graphite Light", "Graphite Dark"] {
            assert_eq!(pair(None, None, chosen), "Graphite Light + Graphite Dark");
        }
        assert_eq!(
            pair(Some("Graphite Light"), Some("Graphite Dark"), "Native Dark"),
            "Native Light + Native Dark"
        );
        assert_eq!(
            pair(None, None, "Solarized Dark"),
            "Solarized Light + Solarized Dark"
        );
        assert_eq!(pair(None, None, "Monokai"), "Native Light + Monokai");
        assert_eq!(pair(None, None, "Gone"), "Native Light + Native Dark");
        // The plugin of the chosen one is off: its pair is kept for when it is back.
        assert_eq!(
            pair(None, None, "Carbon Light"),
            "Carbon Light + Carbon Dark"
        );
        assert_eq!(pair(None, None, "Dusk Dark"), "Dusk Light + Dusk Dark");
        // Chosen apart: they stay, also while the plugin of one is off.
        assert_eq!(
            pair(None, Some("Graphite Dark"), "Native Dark"),
            "Native Light + Graphite Dark"
        );
        assert_eq!(
            pair(Some("Gone Light"), Some("Monokai"), "Graphite Dark"),
            "Gone Light + Monokai"
        );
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
