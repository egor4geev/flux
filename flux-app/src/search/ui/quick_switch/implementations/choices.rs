//! The choices of each level: how many there are, which is in use, showing one and choosing one.

use gpui::{App, Context, DismissEvent};

use crate::base::settings::{self, Density, LandscapeScene, LanguageChoice};
use crate::base::theme::{self, Appearance};
use crate::base::ui_scale;
use crate::frame::appearance_settings;
use crate::search::ui::quick_switch::{
    Kept, Level, QuickSwitch, ThemeChoice, other_theme, theme_choice,
};

/// The levels the first level opens: the look first, then the sizes, the icons and the language.
pub(in crate::search::ui::quick_switch) const LEVELS: [Level; 8] = [
    Level::Theme,
    Level::Appearance,
    Level::Landscape,
    Level::Style,
    Level::Density,
    Level::Scale,
    Level::FileIcons,
    Level::Language,
];

/// `None` — as the system is.
pub(in crate::search::ui::quick_switch) const APPEARANCES: [Option<Appearance>; 3] =
    [None, Some(Appearance::Light), Some(Appearance::Dark)];

pub(in crate::search::ui::quick_switch) const DENSITIES: [Density; 2] =
    [Density::Spacious, Density::Compact];

/// The interface languages, in the order of the Language level and of Settings.
pub(in crate::search::ui::quick_switch) const LANGUAGES: [LanguageChoice; 3] = [
    LanguageChoice::System,
    LanguageChoice::English,
    LanguageChoice::Russian,
];

impl QuickSwitch {
    pub(in crate::search::ui::quick_switch) fn row_count(&self) -> usize {
        match self.level {
            Level::Root => LEVELS.len(),
            Level::Theme => self.themes.len(),
            Level::Appearance => APPEARANCES.len(),
            Level::Landscape => LandscapeScene::ALL.len(),
            Level::Style => appearance_settings::STYLES.len(),
            Level::Density => DENSITIES.len(),
            Level::Scale => ui_scale::STEPS.len(),
            Level::FileIcons => self.icon_sets.len(),
            Level::Language => LANGUAGES.len(),
        }
    }

    /// The row of the level that is chosen; `None` — none of them (a scale from the file).
    pub(in crate::search::ui::quick_switch) fn chosen_row(
        &self,
        level: Level,
        cx: &App,
    ) -> Option<usize> {
        let kept = &self.kept;
        match level {
            Level::Root => None,
            Level::Theme => {
                let mut themes = self.themes.iter();
                themes.position(|(theme, _)| theme.name == self.current_theme)
            }
            Level::Appearance => {
                let chosen = match settings::appearance(cx).sync_with_os {
                    true => None,
                    false => Some(self.appearance_of(&self.current_theme)?),
                };
                APPEARANCES.iter().position(|choice| *choice == chosen)
            }
            Level::Landscape => LandscapeScene::ALL
                .iter()
                .position(|scene| *scene == kept.scene),
            Level::Style => {
                let mut styles = appearance_settings::STYLES.iter();
                styles.position(|style| *style == kept.style)
            }
            Level::Density => DENSITIES
                .iter()
                .position(|density| *density == kept.density),
            Level::Scale => {
                let mut steps = ui_scale::STEPS.iter();
                steps.position(|step| (step - kept.scale).abs() < 0.001)
            }
            Level::FileIcons => {
                let mut sets = self.icon_sets.iter();
                sets.position(|set| Some(&set.name) == kept.icons.as_ref())
            }
            Level::Language => {
                let current = settings::appearance(cx).language;
                LANGUAGES.iter().position(|choice| *choice == current)
            }
        }
    }

    fn appearance_of(&self, theme: &str) -> Option<Appearance> {
        let mut themes = self.themes.iter();
        let found = themes.find(|(info, _)| info.name == theme)?;
        Some(found.0.appearance)
    }

    /// The theme of the light or dark look: the counterpart of the current one. As the system is
    /// (`None`) — what following it would show now.
    fn theme_for(&self, appearance: Option<Appearance>, cx: &App) -> String {
        let Some(appearance) = appearance else {
            let (light, dark) = theme::followed_pair(cx);
            return match theme::system_appearance(cx) {
                Appearance::Light => light,
                Appearance::Dark => dark,
            };
        };
        let settings = settings::appearance(cx);
        let paired = match appearance {
            Appearance::Light => settings.light_theme,
            Appearance::Dark => settings.dark_theme,
        };
        let themes = self.themes.iter().map(|(theme, _)| theme);
        other_theme(&self.current_theme, appearance, paired.as_deref(), themes)
    }

    /// Row `index` as if it were chosen: the window looks that way until the popup goes. The
    /// language is only chosen.
    pub(in crate::search::ui::quick_switch) fn show(&self, index: usize, cx: &mut App) {
        let mut shown = self.kept.clone();
        match self.level {
            Level::Root | Level::Language => return,
            Level::Theme => {
                if let Some((theme, _)) = self.themes.get(index) {
                    theme::preview(Some(&theme.name), cx);
                }
                return;
            }
            Level::Appearance => {
                if let Some(appearance) = APPEARANCES.get(index) {
                    theme::preview(Some(&self.theme_for(*appearance, cx)), cx);
                }
                return;
            }
            Level::Landscape => shown.scene = LandscapeScene::ALL[index],
            Level::Style => shown.style = appearance_settings::STYLES[index],
            Level::Density => shown.density = DENSITIES[index],
            Level::Scale => shown.scale = ui_scale::STEPS[index],
            Level::FileIcons => shown.icons = Some(self.icon_sets[index].name.clone()),
        }
        shown.put(cx);
    }

    /// What is chosen is in use again.
    pub(in crate::search::ui::quick_switch) fn restore(&self, cx: &mut App) {
        theme::preview(None, cx);
        self.kept.put(cx);
    }

    /// Applies row `index`: opens a level, or puts a choice in use for good and closes the popup.
    pub(in crate::search::ui::quick_switch) fn choose(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        if index >= self.row_count() {
            return;
        }
        match self.level {
            Level::Root => {
                self.root_selected = index;
                return self.enter(LEVELS[index], cx);
            }
            Level::Theme => self.choose_theme(index, cx),
            Level::Appearance => match APPEARANCES[index] {
                None => {
                    theme::preview(None, cx);
                    theme::set_sync_with_os(true, cx);
                }
                Some(appearance) => {
                    let name = self.theme_for(Some(appearance), cx);
                    theme::set_sync_with_os(false, cx);
                    theme::select(&name, cx);
                }
            },
            Level::Language => appearance_settings::set_language(LANGUAGES[index], cx),
            _ => {
                self.show(index, cx);
                self.kept = Kept::now(cx);
            }
        }
        cx.emit(DismissEvent);
    }

    fn choose_theme(&mut self, index: usize, cx: &mut Context<Self>) {
        let picked = self.themes[index].0.clone();
        let sync = settings::appearance(cx).sync_with_os;
        let system = theme::system_appearance(cx);
        match theme_choice(sync, system, picked.appearance) {
            ThemeChoice::Select => theme::select(&picked.name, cx),
            ThemeChoice::SelectFor(appearance) => {
                theme::select_with_pair(&picked.name, appearance, cx)
            }
            ThemeChoice::StopSyncAndSelect => {
                theme::set_sync_with_os(false, cx);
                theme::select(&picked.name, cx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_level_is_offered_and_a_digit_reaches_it() {
        assert_eq!(LEVELS[0], Level::Theme);
        assert_eq!(LEVELS[LEVELS.len() - 1], Level::Language);
        assert!(LEVELS.len() <= 9);
        assert!(!LEVELS.contains(&Level::Root));
        assert_eq!(LANGUAGES[0], LanguageChoice::System);
    }
}
