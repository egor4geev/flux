use gpui::{FocusHandle, SharedString};

use crate::ui::composer::MenuRow;

/// The menu of a picker: headings, choices with what they do, a note. The keys are those of every
/// menu ([`flux_base::context_menu`]).
pub(in crate::ui::composer) struct PickerMenu {
    pub(in crate::ui::composer) title: Option<SharedString>,
    pub(in crate::ui::composer) rows: Vec<MenuRow>,
    pub(in crate::ui::composer) width: f32,
    /// It may not be taller: it opens above its button.
    pub(in crate::ui::composer) max_height: f32,
    pub(in crate::ui::composer) selected: Option<usize>,
    pub(in crate::ui::composer) focus_handle: FocusHandle,
}
