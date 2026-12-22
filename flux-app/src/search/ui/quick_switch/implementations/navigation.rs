use crate::base::theme::Appearance;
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

/// The page of Settings → Appearance a level switches: its title is the level's.
pub(in crate::search::ui::quick_switch) fn page_of(level: Level) -> Page {
    match level {
        Level::Style => Page::Interface,
        Level::FileIcons => Page::FileIcons,
        Level::Language => Page::Language,
        _ => Page::Theme,
    }
}

/// A level's name in the first level: its page's title, or — for the look of the window, which
/// shares the Interface page with the scale — what it switches.
pub(in crate::search::ui::quick_switch) fn level_title(level: Level) -> &'static str {
    match level {
        Level::Style => tr("Interface Style"),
        _ => page_of(level).title(),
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
}
