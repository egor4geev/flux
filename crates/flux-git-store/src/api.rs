//! Events from a window's repositories and the document operations needed to update Git markers.
mod enums {
    pub(super) mod git_event;
}
mod traits {
    pub(super) mod git_document;
}
pub use enums::git_event::GitEvent;
pub use traits::git_document::GitDocument;
