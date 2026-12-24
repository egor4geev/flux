//! The themes that may be chosen, finding one by name, applying it, previewing it.

use std::sync::Arc;

use flux_plugin::registry::PluginEntry;
use gpui::{App, Hsla, SharedString};

use crate::api::{Appearance, ThemeInfo};
#[cfg(target_os = "macos")]
use crate::model::theme::appkit;
use crate::model::theme::implementations::accent::with_chosen_accent;
use crate::model::theme::implementations::code_colors::with_chosen_code_colors;
use crate::model::theme::{
    NATIVE_DARK, NATIVE_LIGHT, PALETTES, Theme, Themes, palette_of, parse_theme, system_appearance,
};
use crate::settings;

pub const FLUX_NIGHT: &str = "Flux Night";

pub const FLUX_DAY: &str = "Flux Day";

/// The themes in the code, there without any plugin: the default pair and the bases.
const BUNDLED: [(&str, Appearance); 4] = [
    (NATIVE_DARK, Appearance::Dark),
    (NATIVE_LIGHT, Appearance::Light),
    (FLUX_NIGHT, Appearance::Dark),
    (FLUX_DAY, Appearance::Light),
];

/// A theme's place among those offered: the palettes in their order, Flux Night and Flux Day, then
/// the plugins' themes as they come.
fn rank(name: &str) -> usize {
    PALETTES
        .iter()
        .flat_map(|palette| [palette.dark, palette.light])
        .chain([FLUX_NIGHT, FLUX_DAY])
        .position(|known| known == name)
        .unwrap_or(usize::MAX)
}

/// Reads the theme files of `plugins` (the turned-on ones) and applies the chosen theme. Returns
/// the problems found (plugin id, what), for the plugins' logs.
pub fn load_plugin_themes(plugins: &[Arc<PluginEntry>], cx: &mut App) -> Vec<(String, String)> {
    let mut themes = Vec::new();
    let mut problems = Vec::new();
    for entry in plugins {
        for spec in &entry.manifest.themes {
            let text = entry
                .files
                .read(&spec.file)
                .ok_or_else(|| format!("{} is missing", spec.file))
                .and_then(|bytes| {
                    String::from_utf8(bytes.into_owned())
                        .map_err(|_| format!("{} is not UTF-8", spec.file))
                });
            match text
                .and_then(|text| parse_theme(&text).map_err(|err| format!("{}: {err}", spec.file)))
            {
                Ok(theme) => {
                    themes.push((SharedString::from(entry.id().to_string()), Arc::new(theme)))
                }
                Err(problem) => problems.push((entry.id().to_string(), problem)),
            }
        }
    }
    cx.default_global::<Themes>().themes = themes;
    #[cfg(feature = "scenario")]
    scenario::listen(cx);
    apply(cx);
    problems
}

/// A scenario switches themes without the Settings page: `action:theme::NextTheme` shows the next
/// theme of [`available`] (and chooses it), as a person would on the Theme page.
#[cfg(feature = "scenario")]
pub mod scenario {
    use gpui::{App, actions};

    actions!(theme, [NextTheme]);

    /// Listens to [`NextTheme`] once per process.
    pub fn listen(cx: &mut App) {
        static LISTENING: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        if LISTENING.set(()).is_err() {
            return;
        }
        cx.on_action(|_: &NextTheme, cx| {
            let themes = super::available(cx);
            let current = super::Theme::get(cx).name.clone();
            let index = themes.iter().position(|theme| theme.name == current);
            let next = index.map_or(0, |index| (index + 1) % themes.len());
            let name = themes[next].name.clone();
            super::select(&name, cx);
        });
    }
}

/// The themes that may be chosen: the plugins' ones, and those in the code (`BUNDLED`) when no
/// plugin brings them. Flux's own come first (`rank`).
pub fn available(cx: &App) -> Vec<ThemeInfo> {
    let mut list: Vec<ThemeInfo> = Vec::new();
    if let Some(themes) = cx.try_global::<Themes>() {
        for (plugin, theme) in &themes.themes {
            list.retain(|known| known.name != theme.name);
            list.push(ThemeInfo {
                name: theme.name.clone(),
                appearance: theme.appearance,
                plugin: Some(plugin.clone()),
            });
        }
    }
    for (name, appearance) in BUNDLED {
        if !list.iter().any(|theme| theme.name.as_ref() == name) {
            list.push(ThemeInfo {
                name: name.into(),
                appearance,
                plugin: None,
            });
        }
    }
    list.sort_by_key(|theme| rank(&theme.name));
    list
}

/// Themes the catalog renamed (part 10.7): the old name and the new one. The settings may hold
/// either — chosen before the rename or after — and the installed plugin may bring either — updated
/// or not yet: a theme is found by both, and the user keeps their theme across the rename.
const RENAMED: &[(&str, &str)] = &[
    ("Darcula", "Classic Dark"),
    ("IntelliJ Light", "Classic Light"),
];

/// The other name of a renamed theme: the new one for the old, the old one for the new.
fn other_name(name: &str) -> Option<&'static str> {
    RENAMED.iter().find_map(|(old, new)| {
        if *old == name {
            Some(*new)
        } else if *new == name {
            Some(*old)
        } else {
            None
        }
    })
}

/// `name` and `other` are the same theme: the same name, or the two names of a renamed one.
pub fn same_theme(name: &str, other: &str) -> bool {
    name == other || other_name(name) == Some(other)
}

/// The plugins' theme named `name` (or by its other name, [`RENAMED`]): the last plugin's wins, as
/// in [`available`]; a theme under its very name wins over one under the other name.
fn find_plugin_theme<'a>(
    themes: &'a [(SharedString, Arc<Theme>)],
    name: &str,
) -> Option<&'a Theme> {
    let by = |wanted: &str| {
        themes
            .iter()
            .rev()
            .find(|(_, theme)| theme.name.as_ref() == wanted)
            .map(|(_, theme)| theme.as_ref())
    };
    by(name).or_else(|| other_name(name).and_then(by))
}

/// A theme by name (or by its other name, if the catalog renamed it): a plugin's, or a bundled base
/// (previews of themes not shown).
pub fn by_name(name: &str, cx: &App) -> Option<Theme> {
    let from_plugin = cx
        .try_global::<Themes>()
        .and_then(|themes| find_plugin_theme(&themes.themes, name).cloned());
    from_plugin.or_else(|| match name {
        NATIVE_DARK => Some(Theme::native(Appearance::Dark)),
        NATIVE_LIGHT => Some(Theme::native(Appearance::Light)),
        FLUX_NIGHT => Some(Theme::flux_night()),
        FLUX_DAY => Some(Theme::flux_day()),
        _ => None,
    })
}

/// The appearance the name of a theme tells, for a theme that isn't there to be asked (its plugin is
/// off or removed): that of its palette, or the word its author put into the name, as the two themes
/// of a scheme are named ("Solarized Light").
pub(in crate::model::theme) fn named_appearance(name: &str) -> Option<Appearance> {
    let bundled = BUNDLED.iter().find(|(known, _)| *known == name);
    if let Some((_, appearance)) = bundled {
        return Some(*appearance);
    }
    if let Some(palette) = palette_of(name) {
        return Some(match palette.light == name {
            true => Appearance::Light,
            false => Appearance::Dark,
        });
    }
    let word = |name: &str| {
        name.rsplit(|c: char| !c.is_alphanumeric())
            .find_map(|word| {
                [("light", Appearance::Light), ("dark", Appearance::Dark)]
                    .into_iter()
                    .find(|(mode, _)| word.eq_ignore_ascii_case(mode))
                    .map(|(_, appearance)| appearance)
            })
    };
    word(name).or_else(|| other_name(name).and_then(word))
}

/// The appearance of Native in place of the theme `name` that is gone: the system's while the theme
/// follows it, otherwise the one the name tells. A light window stays light.
fn stand_in(name: &str, system: Option<Appearance>) -> Appearance {
    system
        .or_else(|| named_appearance(name))
        .unwrap_or(Appearance::Dark)
}

/// The theme the settings choose now: the one chosen, or — when it follows macOS — the light or
/// dark one for the system's appearance.
pub fn chosen(cx: &App) -> SharedString {
    let appearance = settings::appearance(cx);
    let system = system_appearance(cx);
    let name = if appearance.sync_with_os {
        match system {
            Appearance::Light => appearance.light_theme.as_deref().unwrap_or(NATIVE_LIGHT),
            Appearance::Dark => appearance.dark_theme.as_deref().unwrap_or(NATIVE_DARK),
        }
    } else {
        appearance.theme.as_deref().unwrap_or(NATIVE_DARK)
    };
    SharedString::from(name.to_string())
}

/// Puts the theme to show into the global [`Theme`]: the preview, otherwise the chosen one,
/// otherwise Native of the same appearance ([`stand_in`]; the choice stays in the settings, and the
/// theme is back with its plugin) — with the accent and the colors of the code chosen apart from it,
/// and the surfaces of the window's look (Flat makes them opaque, part 10.4). Windows redraw; editors
/// take the new highlighting colors.
pub fn apply(cx: &mut App) {
    let preview = cx
        .try_global::<Themes>()
        .and_then(|themes| themes.preview.clone());
    let following = preview.is_none() && settings::appearance(cx).sync_with_os;
    let name = preview.unwrap_or_else(|| chosen(cx));
    let theme = by_name(&name, cx).unwrap_or_else(|| {
        Theme::native(stand_in(&name, following.then(|| system_appearance(cx))))
    });
    let theme = with_chosen_accent(with_chosen_code_colors(theme, cx), cx);
    let theme = with_surfaces_for(settings::ui_style(cx), theme);
    // The windows' own appearance (the frame's hairline, the traffic lights, the system's file
    // panels) is the theme's; a theme that follows macOS lets macOS decide, so a change of the
    // system's appearance still reaches the windows.
    #[cfg(target_os = "macos")]
    appkit::set_app_appearance((!following).then_some(theme.appearance));
    #[cfg(not(target_os = "macos"))]
    let _ = following;
    // The whole theme: a theme file edited in a plugin under development may change any part.
    let same = cx
        .try_global::<Theme>()
        .is_some_and(|current| *current == theme);
    if !same {
        cx.set_global(theme);
        cx.refresh_windows();
    }
}

/// A theme's surfaces for the look of the window (part 10.4). Islands keep the glass: the frame and
/// the islands let the blurred desktop through. A Flat window is opaque, so the frame takes its own
/// color without the transparency, the islands become their color laid over it, and the frame's
/// glow goes; popovers (`elevated`) keep theirs — they float in both looks.
pub fn with_surfaces_for(style: settings::UiStyle, mut theme: Theme) -> Theme {
    if style == settings::UiStyle::Flat {
        let ui = &mut theme.ui;
        let frame = Hsla { a: 1., ..ui.frame };
        ui.frame = frame;
        ui.island = frame.blend(ui.island);
        ui.editor = frame.blend(ui.editor);
        ui.frame_glow = Hsla {
            a: 0.,
            ..ui.frame_glow
        };
    }
    theme
}

/// Chooses a theme (Settings, Quick Switch): saved in the settings and shown.
pub fn select(name: &str, cx: &mut App) {
    settings::update_appearance(cx, |appearance| appearance.theme = Some(name.to_string()));
    cx.default_global::<Themes>().preview = None;
    apply(cx);
}

/// Shows a theme for a moment without choosing it; `None` — back to the chosen one.
pub fn preview(name: Option<&str>, cx: &mut App) {
    cx.default_global::<Themes>().preview = name.map(|name| SharedString::from(name.to_string()));
    apply(cx);
}

/// Chooses the theme for macOS's light or dark appearance (when the theme follows macOS).
pub fn select_for(appearance: Appearance, name: &str, cx: &mut App) {
    settings::update_appearance(cx, |settings| match appearance {
        Appearance::Light => settings.light_theme = Some(name.to_string()),
        Appearance::Dark => settings.dark_theme = Some(name.to_string()),
    });
    cx.default_global::<Themes>().preview = None;
    apply(cx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{rgb, rgba};

    /// A renamed theme (part 10.7) is found by either name: an old setting with the updated plugin,
    /// a new setting with the plugin not updated yet; a theme under the very name wins.
    #[test]
    fn renamed_themes_are_found_by_both_names() {
        let named = |name: &str, appearance: Appearance| {
            let mut theme = Theme::base(appearance);
            theme.name = SharedString::from(name.to_string());
            (SharedString::from("flux.darcula"), Arc::new(theme))
        };
        let updated = [
            named("Classic Dark", Appearance::Dark),
            named("Classic Light", Appearance::Light),
        ];
        let found = |themes: &[(SharedString, Arc<Theme>)], name: &str| {
            find_plugin_theme(themes, name).map(|theme| theme.name.to_string())
        };
        assert_eq!(found(&updated, "Darcula").as_deref(), Some("Classic Dark"));
        assert_eq!(
            found(&updated, "IntelliJ Light").as_deref(),
            Some("Classic Light")
        );
        assert_eq!(
            found(&updated, "Classic Dark").as_deref(),
            Some("Classic Dark")
        );
        let old = [named("Darcula", Appearance::Dark)];
        assert_eq!(found(&old, "Classic Dark").as_deref(), Some("Darcula"));
        assert_eq!(found(&old, "Solarized Dark"), None);
        // Both installed (a plugin under development next to the catalog's): the very name wins.
        let both = [
            named("Darcula", Appearance::Dark),
            named("Classic Dark", Appearance::Dark),
        ];
        assert_eq!(found(&both, "Darcula").as_deref(), Some("Darcula"));
        assert!(same_theme("Darcula", "Classic Dark"));
        assert!(same_theme("Classic Light", "IntelliJ Light"));
        assert!(same_theme("Flux Night", "Flux Night"));
        assert!(!same_theme("Darcula", "Classic Light"));
    }

    #[test]
    fn native_stands_in_with_the_same_appearance() {
        use Appearance::{Dark, Light};
        for (name, appearance) in [
            ("Graphite Light", Light),
            ("Carbon Dark", Dark),
            ("Warm Gray Light", Light),
            (FLUX_DAY, Light),
            (FLUX_NIGHT, Dark),
            ("Solarized Light", Light),
            ("IntelliJ Light", Light),
            ("Darcula", Dark),
            ("Someone's light-soft", Light),
            // The name tells nothing: the default.
            ("Highlights", Dark),
            ("", Dark),
        ] {
            assert_eq!(stand_in(name, None), appearance, "{name}");
            // Following the system, its appearance decides.
            for system in [Light, Dark] {
                assert_eq!(stand_in(name, Some(system)), system, "{name}");
            }
        }
        assert_eq!(named_appearance("Highlights"), None);
    }

    /// Flux's own themes are offered first, in the palettes' order; the plugins' keep theirs.
    #[test]
    fn the_palettes_are_offered_first() {
        let mut names = vec![
            "Solarized Dark",
            FLUX_DAY,
            "Carbon Light",
            "Classic Dark",
            FLUX_NIGHT,
            NATIVE_LIGHT,
            NATIVE_DARK,
        ];
        names.sort_by_key(|name| rank(name));
        assert_eq!(
            names,
            [
                NATIVE_DARK,
                NATIVE_LIGHT,
                "Carbon Light",
                FLUX_NIGHT,
                FLUX_DAY,
                "Solarized Dark",
                "Classic Dark",
            ]
        );
        for (name, appearance) in BUNDLED {
            let theme = match name {
                NATIVE_DARK | NATIVE_LIGHT => Theme::native(appearance),
                _ => Theme::base(appearance),
            };
            assert_eq!((theme.name.as_ref(), theme.appearance), (name, appearance));
        }
    }

    /// The bases name every token (the plugins' themes are built on them).
    #[test]
    fn bundled_themes_are_complete() {
        let night = Theme::flux_night();
        assert_eq!(night.name.as_ref(), FLUX_NIGHT);
        assert_eq!(night.appearance, Appearance::Dark);
        // Spot checks of what Flux Night was in the code (the whole of it matched when it moved
        // into the file).
        assert_eq!(night.ui.island, Hsla::from(rgba(0x0d1018e6)));
        assert_eq!(night.ui.accent, Hsla::from(rgb(0x8590ff)));
        assert_eq!(night.ui.graph_lanes[2], Hsla::from(rgb(0xb48cff)));
        assert_eq!(night.terminal.ansi[15], Hsla::from(rgb(0xf0f6fc)));
        assert_eq!(
            night.style_for("keyword").unwrap().color,
            Hsla::from(rgb(0xff7b72))
        );
        assert!(night.style_for("text.title").unwrap().bold);
        let day = Theme::flux_day();
        assert_eq!(day.name.as_ref(), FLUX_DAY);
        assert_eq!(day.appearance, Appearance::Light);
        assert_ne!(day.ui.island, night.ui.island);
        // Highlighting maps captures to scopes by position: every theme lists the scopes in the
        // same order, so code highlighted under one theme (hover, the chat) reads under another.
        assert_eq!(day.syntax_scopes(), night.syntax_scopes());
    }
}
