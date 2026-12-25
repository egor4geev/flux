use crate::ui::dialog::Dialog;

/// An answered dialog as it was drawn, for its exit.
pub(in crate::ui::dialog) struct Answered {
    pub(in crate::ui::dialog) dialog: Dialog,
    pub(in crate::ui::dialog) selected: Option<usize>,
    pub(in crate::ui::dialog) dont_ask_again: bool,
    pub(in crate::ui::dialog) unfolded: bool,
    /// Its ticket's entity: the key of its card.
    pub(in crate::ui::dialog) key: u64,
}
