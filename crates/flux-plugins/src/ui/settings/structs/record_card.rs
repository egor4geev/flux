use gpui::FocusHandle;

/// How a record of a `records` setting looks; the record itself is in the settings, at the same place.
pub(in crate::ui::settings) struct RecordCard {
    pub(in crate::ui::settings) id: u64,
    pub(in crate::ui::settings) expanded: bool,
    /// The keyboard at its header.
    pub(in crate::ui::settings) focus: FocusHandle,
}
