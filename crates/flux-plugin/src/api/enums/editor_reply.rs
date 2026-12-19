//! The window's reply to an [`EditorCall`], in the same order of kinds.

use crate::api::types::{EditorInfo, Range};

/// The window's reply to an [`EditorCall`], in the same order of kinds.
///
/// [`EditorCall`]: crate::api::EditorCall
#[derive(Debug, Clone, PartialEq)]
pub enum EditorReply {
    /// `Active`.
    Editor(Option<EditorInfo>),
    /// `List`.
    Editors(Vec<EditorInfo>),
    /// `Text`.
    Text(Option<String>),
    /// `Selections`.
    Selections(Vec<Range>),
    /// `SetSelections`, `Edit`, `Save`.
    Done(Result<(), String>),
    /// `Open`: the document's id.
    Opened(Result<u64, String>),
}
