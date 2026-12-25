//! The window's reply to a [`WindowCall`].

use crate::api::agent::OpenChat;
use crate::api::diagnostics::FileDiagnostics;
use crate::api::git::{Branch, Change, Repository};

/// The window's reply to a [`WindowCall`].
///
/// [`WindowCall`]: crate::api::WindowCall
#[derive(Debug, Clone, PartialEq)]
pub enum WindowReply {
    Done(Result<(), String>),
    /// A terminal's id.
    Opened(Result<u64, String>),
    Repositories(Vec<Repository>),
    Changes(Vec<Change>),
    Text(Result<String, String>),
    Diagnostics(Vec<FileDiagnostics>),
    Branches(Result<Vec<Branch>, String>),
    /// A new Claude session's id (the CLI's).
    Session(Result<String, String>),
    /// The chats open in the window (API 0.12).
    Chats(Vec<OpenChat>),
}
