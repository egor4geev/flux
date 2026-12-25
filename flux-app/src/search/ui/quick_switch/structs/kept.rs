use gpui::SharedString;

use crate::base::settings::{Density, LandscapeScene, UiStyle};

/// The chosen values: what is looked at in the popup is put in use at once, and leaving it without
/// a choice brings these back. (A theme is looked at without being put in the settings.)
#[derive(Debug, Clone, PartialEq)]
pub(in crate::search::ui::quick_switch) struct Kept {
    pub(in crate::search::ui::quick_switch) style: UiStyle,
    pub(in crate::search::ui::quick_switch) density: Density,
    pub(in crate::search::ui::quick_switch) scale: f32,
    pub(in crate::search::ui::quick_switch) scene: LandscapeScene,
    pub(in crate::search::ui::quick_switch) icons: Option<SharedString>,
}
