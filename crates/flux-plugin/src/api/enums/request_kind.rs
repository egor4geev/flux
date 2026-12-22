//! What a session waits on: a permission, Claude's questions, the plan.

use crate::api::{PermissionRequest, RemoteQuestion};

#[derive(Debug, Clone, PartialEq)]
pub enum RequestKind {
    /// Allow a tool call: a command, an edit, a fetch, an MCP tool, a path outside the project.
    Permission(PermissionRequest),
    /// Claude's questions with options, answered together.
    Questions(Vec<RemoteQuestion>),
    /// The plan of plan mode, for approval: Markdown.
    Plan(String),
}
