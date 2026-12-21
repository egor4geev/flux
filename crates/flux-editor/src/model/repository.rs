//! Bind the repository model to open documents without depending on the Git window.

mod implementations {
    pub(super) mod editor;
}

pub use implementations::editor::GitStore;
