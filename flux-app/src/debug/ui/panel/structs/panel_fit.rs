/// What there is room for in a panel of this width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::debug::ui::panel) struct PanelFit {
    /// Two parts side by side; without it they take turns.
    pub(in crate::debug::ui::panel) columns: bool,
    /// The name of what is debugged.
    pub(in crate::debug::ui::panel) title: bool,
    /// The debugger's name.
    pub(in crate::debug::ui::panel) adapter: bool,
    /// The word "Debug" beside the bug.
    pub(in crate::debug::ui::panel) word: bool,
}
