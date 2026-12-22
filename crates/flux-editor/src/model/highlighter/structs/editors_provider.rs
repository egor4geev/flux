use gpui::{App, Entity};

use crate::Editor;

/// Returns all open editors across the application windows for the parse-tree sweep.
pub type EditorsProviderFn = fn(&App) -> Vec<Entity<Editor>>;

/// App-level hook supplying open editors to the background syntax-tree sweep without knowing
/// `Workspace`.
pub(in crate::model::highlighter) struct EditorsProvider(
    pub(in crate::model::highlighter) EditorsProviderFn,
);
