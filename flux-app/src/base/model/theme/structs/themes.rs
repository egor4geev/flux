use std::sync::Arc;

use gpui::SharedString;

use crate::base::model::theme::Theme;

/// The themes of the turned-on plugins, and what is shown now.
#[derive(Default)]
pub(in crate::base::model::theme) struct Themes {
    /// By plugin, in the plugins' order; a later theme with the same name wins.
    pub(in crate::base::model::theme) themes: Vec<(SharedString, Arc<Theme>)>,
    /// A theme shown for a moment instead of the chosen one (Quick Switch, the theme page).
    pub(in crate::base::model::theme) preview: Option<SharedString>,
}
