use gpui::{App, EntityId, Window};
/// Resolves the plugin destination for a window without depending on its root view.
pub(in crate::ui::links) struct WindowStore(
    pub(in crate::ui::links) fn(&Window, &App) -> Option<EntityId>,
);
