use std::sync::Arc;

use crate::model::icon_themes::{IconTheme, Rules};

#[derive(Default)]
pub(in crate::model::icon_themes) struct State {
    pub(in crate::model::icon_themes) themes: Vec<Arc<IconTheme>>,
    /// The language plugins' icons, as rules.
    pub(in crate::model::icon_themes) languages: Rules,
    /// The set in use; none — Flux's own icons.
    pub(in crate::model::icon_themes) active: Option<Arc<IconTheme>>,
}
