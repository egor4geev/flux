use gpui::{FocusHandle, ScrollHandle, SharedString};

/// The open list of the code's fonts, under its button. The first row is "Auto", then the installed
/// ones.
pub struct FontList {
    pub(in crate::frame::ui::appearance_settings) families: Vec<SharedString>,
    /// The row the keys are at.
    pub(in crate::frame::ui::appearance_settings) cursor: usize,
    pub(in crate::frame::ui::appearance_settings) focus_handle: FocusHandle,
    /// Where the focus was: it goes back when the list closes.
    pub(in crate::frame::ui::appearance_settings) previous_focus: Option<FocusHandle>,
    pub(in crate::frame::ui::appearance_settings) scroll: ScrollHandle,
}
