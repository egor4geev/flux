use gpui::{App, SharedString};

use crate::base::icons::IconName;
use crate::base::settings::{self, Density, LandscapeScene, LanguageChoice};
use crate::base::theme::{Appearance, Theme};
use crate::base::ui_scale;
use crate::frame::appearance_settings;
use crate::i18n::{self, Lang, tr};
use crate::search::ui::quick_switch::{
    APPEARANCES, DENSITIES, LANGUAGES, LEVELS, Level, QuickSwitch, Row, level_title,
};

impl QuickSwitch {
    /// The rows of the level.
    pub(in crate::search::ui::quick_switch) fn rows(&self, cx: &App) -> Vec<Row> {
        let mut rows: Vec<Row> = match self.level {
            Level::Root => LEVELS.map(|level| self.level_row(level, cx)).into(),
            Level::Theme => self
                .themes
                .iter()
                .map(|(theme, swatch)| Row {
                    icon: Some(appearance_icon(theme.appearance)),
                    swatch: *swatch,
                    ..row(theme.name.clone())
                })
                .collect(),
            Level::Appearance => APPEARANCES
                .map(|appearance| Row {
                    icon: Some(appearance.map_or(IconName::LayoutSplit, appearance_icon)),
                    ..row(appearance_name(appearance))
                })
                .into(),
            Level::Landscape => LandscapeScene::ALL
                .map(|scene| row(scene_name(scene)))
                .into(),
            Level::Style => appearance_settings::STYLES
                .map(|style| row(appearance_settings::style_name(style)))
                .into(),
            Level::Density => DENSITIES.map(|density| row(density_name(density))).into(),
            Level::Scale => ui_scale::STEPS
                .iter()
                .map(|step| row(ui_scale::label(*step)))
                .collect(),
            Level::FileIcons => {
                let ui = Theme::ui(cx);
                self.icon_sets
                    .iter()
                    .map(|set| Row {
                        samples: appearance_settings::sample_icons(&set.name, &ui)
                            .into_iter()
                            .take(4)
                            .collect(),
                        ..row(set.name.clone())
                    })
                    .collect()
            }
            Level::Language => LANGUAGES
                .map(|choice| Row {
                    detail: (choice == LanguageChoice::System)
                        .then(|| i18n::lang_name(i18n::system_lang()).into()),
                    ..row(language_name(choice))
                })
                .into(),
        };
        if let Some(chosen) = self
            .chosen_row(self.level, cx)
            .and_then(|row| rows.get_mut(row))
        {
            chosen.checked = true;
        }
        rows
    }

    /// A row of the first level: what it switches and what is chosen there.
    fn level_row(&self, level: Level, cx: &App) -> Row {
        let kept = &self.kept;
        let appearance = settings::appearance(cx);
        let (icon, detail): (IconName, Option<SharedString>) = match level {
            Level::Root | Level::Theme => (IconName::Palette, Some(self.current_theme.clone())),
            Level::Appearance => {
                let chosen = match appearance.sync_with_os {
                    true => None,
                    false => Some(Theme::get(cx).appearance),
                };
                (IconName::Moon, Some(appearance_name(chosen).into()))
            }
            Level::Landscape => (IconName::Eye, Some(scene_name(kept.scene).into())),
            Level::Style => (
                IconName::Sidebar,
                Some(appearance_settings::style_name(kept.style).into()),
            ),
            Level::Density => (IconName::Menu, Some(density_name(kept.density).into())),
            Level::Scale => (IconName::Fit, Some(ui_scale::label(kept.scale).into())),
            Level::FileIcons => (IconName::File, kept.icons.clone()),
            Level::Language => (
                IconName::Globe,
                Some(language_name(appearance.language).into()),
            ),
        };
        Row {
            icon: Some(icon),
            detail,
            ..row(level_title(level))
        }
    }
}

fn row(label: impl Into<SharedString>) -> Row {
    Row {
        label: label.into(),
        ..Row::default()
    }
}

fn appearance_icon(appearance: Appearance) -> IconName {
    match appearance {
        Appearance::Dark => IconName::Moon,
        Appearance::Light => IconName::Sun,
    }
}

fn appearance_name(appearance: Option<Appearance>) -> &'static str {
    match appearance {
        None => tr("System"),
        Some(Appearance::Light) => tr("Light"),
        Some(Appearance::Dark) => tr("Dark"),
    }
}

fn density_name(density: Density) -> &'static str {
    match density {
        Density::Spacious => tr("Spacious"),
        Density::Compact => tr("Compact"),
    }
}

/// As Settings → Appearance names them.
fn scene_name(scene: LandscapeScene) -> &'static str {
    match scene {
        LandscapeScene::Alps => tr("Alps"),
        LandscapeScene::Fjords => tr("Fjords"),
        LandscapeScene::Forest => tr("Conifer forest"),
        LandscapeScene::Fuji => tr("Fuji"),
        LandscapeScene::Kamchatka => tr("Kamchatka"),
        LandscapeScene::Off => tr("No picture"),
    }
}

fn language_name(choice: LanguageChoice) -> &'static str {
    match choice {
        LanguageChoice::System => tr("System"),
        LanguageChoice::English => i18n::lang_name(Lang::En),
        LanguageChoice::Russian => i18n::lang_name(Lang::Ru),
    }
}
