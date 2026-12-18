use std::path::PathBuf;

use crate::ToolCall;

impl ToolCall {
    pub fn edited_path(&self) -> Option<&PathBuf> {
        match self {
            ToolCall::Edit { path, .. }
            | ToolCall::Write { path, .. }
            | ToolCall::NotebookEdit { path } => Some(path),
            _ => None,
        }
    }
}
