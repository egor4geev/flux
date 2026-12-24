use gpui::SharedString;

/// A tool or an indicator on the scheme of the window; also what is under the pointer while it is
/// dragged.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::frame::ui::settings_look) struct DeskMark {
    pub id: SharedString,
    pub label: SharedString,
    /// The asset path of a tool's icon; an indicator has none.
    pub icon: Option<SharedString>,
}
