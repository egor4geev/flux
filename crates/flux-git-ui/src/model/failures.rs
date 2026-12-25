//! Why a server refused or didn't answer, read from git's own words (English whatever the locale: git is started with
//! `LANGUAGE=en`). The dialog that says it is in `ui::failures`.

/// The enums, one per file.
mod enums {
    pub(super) mod git_failure;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod git_failure;
    pub(super) mod words;
}

pub(crate) use enums::git_failure::GitFailure;
pub(crate) use implementations::words::without_progress;
