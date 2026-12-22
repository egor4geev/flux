//! Dragged editor tab payload and its floating preview under the pointer.

/// The structs, one per file.
mod structs {
    pub(super) mod dragged_editor_tab;
}
/// Trait implementations.
mod implementations {
    mod dragged_editor_tab;
}

pub use structs::dragged_editor_tab::DraggedEditorTab;
