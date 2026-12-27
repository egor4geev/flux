use flux_base::input::TextInput;
use gpui::{Entity, WeakFocusHandle};

/// One edit session. Never carry an unfinished name or scope over to another page.
pub(in crate::ui::panel) struct SaveForm {
    pub(in crate::ui::panel) board_id: String,
    pub(in crate::ui::panel) input: Entity<TextInput>,
    pub(in crate::ui::panel) shared: bool,
    pub(in crate::ui::panel) previous_focus: Option<WeakFocusHandle>,
}
