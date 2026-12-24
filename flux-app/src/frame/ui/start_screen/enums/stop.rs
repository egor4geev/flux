/// Where the keyboard is on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::frame::ui::start_screen) enum Stop {
    Field,
    Project,
    Agent,
    Mode,
    /// «Continue» and «Projects»: ← and → choose.
    Shelf,
    OpenProject,
    NewProject,
    /// The list: ↑ and ↓ choose a row.
    List,
}
