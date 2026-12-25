use gpui::App;

use crate::base::settings::{
    self, AppearanceSettings, Density, ICON_SIZE, PanelsSettings, WelcomeSettings,
};
use crate::base::theme;
use crate::welcome::ui::whats_new::Choices;

/// The icons of the compact interface.
const SMALL_ICONS: f32 = 14.;

impl Choices {
    /// As the settings have it now.
    pub(in crate::welcome::ui::whats_new) fn current(cx: &App) -> Self {
        Self::of(
            &settings::panels(cx),
            &settings::appearance(cx),
            &settings::welcome(cx),
        )
    }

    fn of(
        panels: &PanelsSettings,
        appearance: &AppearanceSettings,
        welcome: &WelcomeSettings,
    ) -> Self {
        Self {
            first: panels.first,
            console: panels.console,
            compact: appearance.density == Density::Compact,
            after_updates: welcome.whats_new,
        }
    }

    /// Writes what differs from `before` to the settings.
    pub(in crate::welcome::ui::whats_new) fn save(self, before: Self, cx: &mut App) {
        if (self.first, self.console) != (before.first, before.console) {
            settings::update_panels(cx, |panels| {
                panels.first = self.first;
                panels.console = self.console;
            });
        }
        if self.compact != before.compact {
            settings::update_appearance(cx, |appearance| make_compact(appearance, self.compact));
            theme::apply_fonts(cx);
        }
        if self.after_updates != before.after_updates {
            settings::update_welcome(cx, |welcome| welcome.whats_new = self.after_updates);
        }
        cx.refresh_windows();
    }
}

/// The compact interface has smaller icons too, but a size the user chose stays.
fn make_compact(appearance: &mut AppearanceSettings, compact: bool) {
    let (density, from, to) = match compact {
        true => (Density::Compact, ICON_SIZE, SMALL_ICONS),
        false => (Density::Spacious, SMALL_ICONS, ICON_SIZE),
    };
    appearance.density = density;
    if (appearance.icon_size - from).abs() < 0.001 {
        appearance.icon_size = to;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compact_interface_keeps_icons_of_ones_own_size() {
        let mut appearance = AppearanceSettings::default();
        make_compact(&mut appearance, true);
        assert_eq!(appearance.density, Density::Compact);
        assert_eq!(appearance.icon_size, SMALL_ICONS);
        make_compact(&mut appearance, false);
        assert_eq!(appearance, AppearanceSettings::default());

        appearance.icon_size = 20.;
        make_compact(&mut appearance, true);
        assert_eq!(appearance.icon_size, 20.);
    }
}
