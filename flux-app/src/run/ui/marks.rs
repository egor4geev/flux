//! The marks ▶ in the gutters of the window's documents: what can be run in each, looked for while
//! the text changes, and how it did last, from the run panel. A click comes back as
//! [`MarkClicked`](crate::run::api::MarkClicked).

mod structs {
    pub(super) mod marked_file;
    pub(super) mod run_marks;
}

mod implementations {
    mod looking;
    mod run_marks;
}

use structs::marked_file::MarkedFile;
pub(crate) use structs::run_marks::RunMarks;
