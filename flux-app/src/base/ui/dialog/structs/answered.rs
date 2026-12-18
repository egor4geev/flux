use crate::base::ui::dialog::Dialog;

/// An answered dialog as it was drawn, for its exit.
pub(in crate::base::ui::dialog) struct Answered {
    pub(in crate::base::ui::dialog) dialog: Dialog,
    pub(in crate::base::ui::dialog) selected: Option<usize>,
    pub(in crate::base::ui::dialog) dont_ask_again: bool,
    /// Its ticket's entity: the key of its card.
    pub(in crate::base::ui::dialog) key: u64,
}
