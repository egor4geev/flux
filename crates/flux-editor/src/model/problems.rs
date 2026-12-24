//! The problems of the project as the Problems panel lists them: by file, the files with errors
//! first; the numbers of the status bar; where the arrows go next.

/// The enums, one per file.
mod enums {
    pub(super) mod problem_row;
    pub(super) mod problem_scope;
}
/// The structs, one per file.
mod structs {
    pub(super) mod problem_files;
}
/// The code: the types' methods.
mod implementations {
    pub(super) mod problem_files;
}

pub use enums::problem_row::ProblemRow;
pub use enums::problem_scope::ProblemScope;
pub use structs::problem_files::ProblemFiles;
