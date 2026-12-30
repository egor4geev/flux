/// What there is room for in a panel of this width. The buttons are always there; what they lose
/// is in their tooltips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::run::ui::panel) struct PanelFit {
    /// The tests and the output side by side, and the words on "Rerun Failed"; without
    /// it the two take turns, and the button is its icon.
    pub(in crate::run::ui::panel) columns: bool,
    /// How many tests passed and failed.
    pub(in crate::run::ui::panel) counts: bool,
    /// The skipped tests and the time beside the passed and the failed.
    pub(in crate::run::ui::panel) details: bool,
    /// The words on "Send to Agent" and on the way to its chat.
    pub(in crate::run::ui::panel) wide_bar: bool,
    /// The whole hint of the search over the list.
    pub(in crate::run::ui::panel) whole_hint: bool,
}
