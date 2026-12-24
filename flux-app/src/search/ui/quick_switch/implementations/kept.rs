use gpui::App;

use crate::base::settings;
use crate::base::{components as ui, icon_themes, theme, ui_scale};
use crate::search::ui::quick_switch::Kept;

impl Kept {
    /// What is in use now.
    pub(in crate::search::ui::quick_switch) fn now(cx: &App) -> Self {
        let appearance = settings::appearance(cx);
        Self {
            style: appearance.ui_style,
            density: appearance.density,
            scale: appearance.ui_scale,
            scene: settings::landscape(cx).scene,
            icons: icon_themes::active(),
        }
    }

    /// Puts these values in use, those that differ from the current ones.
    pub(in crate::search::ui::quick_switch) fn put(&self, cx: &mut App) {
        let now = Self::now(cx);
        ui::set_style(self.style, cx);
        if now.density != self.density {
            settings::update_appearance(cx, |appearance| appearance.density = self.density);
            // The code's size follows the density.
            theme::apply_fonts(cx);
        }
        if now.scale != self.scale {
            ui_scale::set(self.scale, cx);
        }
        if now.scene != self.scene {
            settings::update_landscape(cx, |landscape| landscape.scene = self.scene);
        }
        if let Some(icons) = &self.icons
            && now.icons != self.icons
        {
            icon_themes::select(icons, cx);
        }
        if now != *self {
            cx.refresh_windows();
        }
    }
}
