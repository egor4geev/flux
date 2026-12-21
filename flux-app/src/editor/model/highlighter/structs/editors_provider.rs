use gpui::{App, Entity};

use crate::editor::Editor;

/// Returns all open editors across the application windows for the parse-tree sweep.
pub type EditorsProviderFn = fn(&App) -> Vec<Entity<Editor>>;

/// App-level hook supplying open editors to the background syntax-tree sweep without knowing
/// `Workspace`.
pub(in crate::editor::model::highlighter) struct EditorsProvider(
    pub(in crate::editor::model::highlighter) EditorsProviderFn,
);
