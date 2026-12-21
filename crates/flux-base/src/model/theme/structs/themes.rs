use std::sync::Arc;

use gpui::SharedString;

use crate::model::theme::Theme;

/// The themes of the turned-on plugins, and what is shown now.
#[derive(Default)]
pub(in crate::model::theme) struct Themes {
    /// By plugin, in the plugins' order; a later theme with the same name wins.
    pub(in crate::model::theme) themes: Vec<(SharedString, Arc<Theme>)>,
    /// A theme shown for a moment instead of the chosen one (Quick Switch, the theme page).
    pub(in crate::model::theme) preview: Option<SharedString>,
}
