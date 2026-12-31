use crate::debug::ui::panel::Pane;

/// Which parts of the panel are on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::debug::ui::panel) struct Panes {
    pub(in crate::debug::ui::panel) left: Pane,
    pub(in crate::debug::ui::panel) right: Pane,
    /// In a narrow panel.
    pub(in crate::debug::ui::panel) single: Pane,
    /// The right and the single one before the panel turned to the console by itself; none — the
    /// user has chosen a part since.
    pub(in crate::debug::ui::panel) before: Option<(Pane, Pane)>,
}
