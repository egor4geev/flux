use std::collections::HashSet;

use crate::frame::model::settings_view::{Group, Section};

/// What the window of Settings leaves for the next time it opens in this run of Flux.
#[derive(Default)]
pub(in crate::frame::ui::settings_view) struct Remembered {
    /// The page it was closed on.
    pub(in crate::frame::ui::settings_view) section: Option<Section>,
    /// The groups folded in the sidebar.
    pub(in crate::frame::ui::settings_view) folded: HashSet<Group>,
}
