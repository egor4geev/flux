//! The diff beside a list: of the commit chosen in a file's history, of the file chosen in a comparison. The owner says
//! what to compare ([`DiffPane::show`]), the pane keeps one diff and makes another when that changes. The file of the
//! working copy needs its editor: the pane asks for it ([`DiffPaneEvent::Working`]) and gets it back
//! ([`DiffPane::show_working`]).

/// The enums, one per file.
mod enums {
    pub(super) mod diff_pane_event;
}
/// The structs, one per file.
mod structs {
    pub(super) mod diff_pane;
    pub(super) mod diff_target;
}
/// The code of the pane.
mod implementations {
    mod diff_pane;
}

pub(crate) use enums::diff_pane_event::DiffPaneEvent;
pub(crate) use structs::diff_pane::DiffPane;
pub(crate) use structs::diff_target::DiffTarget;
