use crate::base::theme::{Appearance, PALETTES, ThemeInfo, palette_of};
use crate::frame::appearance_settings::Page;
use crate::i18n::tr;
use crate::search::ui::quick_switch::{Level, ThemeChoice};

pub(in crate::search::ui::quick_switch) fn theme_choice(
    sync: bool,
    system: Appearance,
    picked: Appearance,
) -> ThemeChoice {
    match (sync, picked == system) {
        (false, _) => ThemeChoice::Select,
        (true, true) => ThemeChoice::SelectFor(picked),
        (true, false) => ThemeChoice::StopSyncAndSelect,
    }
}

/// The row a digit picks (`1` — the first): numbers as JetBrains' popups show them.
pub(in crate::search::ui::quick_switch) fn digit_row(key: &str, count: usize) -> Option<usize> {
    let digit: usize = key.parse().ok()?;
    (1..=count.min(9)).contains(&digit).then(|| digit - 1)
}

/// The theme that shows `name`'s colors in the other appearance: its palette's, the one named alike
/// («Solarized Dark» → «Solarized Light»), the one chosen for that appearance, else Native.
pub(in crate::search::ui::quick_switch) fn other_theme<'a>(
    name: &str,
    appearance: Appearance,
    paired: Option<&str>,
    themes: impl Iterator<Item = &'a ThemeInfo> + Clone,
) -> String {
    if let Some(palette) = palette_of(name) {
        return palette.theme(appearance).to_string();
    }
    let alike = match appearance {
        Appearance::Light => name.replace("Dark", "Light").replace("Night", "Day"),
        Appearance::Dark => name.replace("Light", "Dark").replace("Day", "Night"),
    };
    let known = |name: &&str| {
        let mut themes = themes.clone();
        themes.any(|theme| theme.name == *name && theme.appearance == appearance)
    };
    [Some(alike.as_str()), paired]
        .into_iter()
        .flatten()
        .find(known)
        .unwrap_or(PALETTES[0].theme(appearance))
        .to_string()
}

/// A level's name, as Settings → Appearance calls what it switches.
pub(in crate::search::ui::quick_switch) fn level_title(level: Level) -> &'static str {
    match level {
        Level::Root | Level::Theme => Page::Theme.title(),
        Level::Appearance => tr("Light or Dark"),
        Level::Landscape => tr("Landscape"),
        Level::Style => tr("Interface Style"),
        Level::Density => tr("Row density"),
        Level::Scale => tr("Scale"),
        Level::FileIcons => Page::FileIcons.title(),
        Level::Language => Page::Language.title(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picked_theme_follows_macos_only_when_it_fits_its_appearance() {
        use Appearance::{Dark, Light};
        assert_eq!(theme_choice(false, Dark, Light), ThemeChoice::Select);
        assert_eq!(theme_choice(false, Light, Light), ThemeChoice::Select);
        assert_eq!(theme_choice(true, Dark, Dark), ThemeChoice::SelectFor(Dark));
        assert_eq!(
            theme_choice(true, Light, Light),
            ThemeChoice::SelectFor(Light)
        );
        // A light theme while macOS is dark: the person wants it now.
        assert_eq!(
            theme_choice(true, Dark, Light),
            ThemeChoice::StopSyncAndSelect
        );
    }

    #[test]
    fn digits_pick_rows() {
        assert_eq!(digit_row("1", 3), Some(0));
        assert_eq!(digit_row("3", 3), Some(2));
        assert_eq!(digit_row("4", 3), None);
        assert_eq!(digit_row("0", 3), None);
        assert_eq!(digit_row("9", 12), Some(8));
        assert_eq!(digit_row("a", 3), None);
        assert_eq!(digit_row("1", 0), None);
    }

    #[test]
    fn the_other_appearance_keeps_the_colors() {
        use Appearance::{Dark, Light};
        let themes = [
            ("Solarized Light", Light),
            ("Dawn", Light),
            ("Flux Night", Dark),
        ]
        .map(|(name, appearance)| ThemeInfo {
            name: name.into(),
            appearance,
            plugin: None,
        });
        let other = |name, appearance, paired| other_theme(name, appearance, paired, themes.iter());
        assert_eq!(other("Graphite Dark", Light, None), "Graphite Light");
        assert_eq!(other("Graphite Dark", Dark, None), "Graphite Dark");
        assert_eq!(
            other("Solarized Dark", Light, Some("Dawn")),
            "Solarized Light"
        );
        assert_eq!(other("Flux Day", Dark, None), "Flux Night");
        assert_eq!(other("Monokai", Light, Some("Dawn")), "Dawn");
        assert_eq!(other("Monokai", Light, Some("Gone")), "Native Light");
    }
}
