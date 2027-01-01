use crate::debug::ui::panel::DriverFit;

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
    /// What the program is doing, beside the dot of its color.
    pub(in crate::debug::ui::panel) state: bool,
    /// Where the program stands, or why, beside that it does.
    pub(in crate::debug::ui::panel) place: bool,
    /// Who drives the program, when an agent has started it.
    pub(in crate::debug::ui::panel) driver: DriverFit,
    /// The words on the button that opens the agent's chat.
    pub(in crate::debug::ui::panel) chat: bool,
    /// The words on the button that takes over and gives back.
    pub(in crate::debug::ui::panel) hand: bool,
    /// Not even the signs fit: the bug and the restart, which the window's header has too, are
    /// gone, and the sign of who drives the program is the button that opens the chat.
    pub(in crate::debug::ui::panel) tight: bool,
}
