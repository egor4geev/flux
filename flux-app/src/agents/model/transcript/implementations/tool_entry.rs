use std::path::Path;

use flux_agent::{ToolCall, ToolEntry};

use crate::agents::model::transcript::CallPath;

impl CallPath for ToolEntry {
    fn call_path(&self) -> Option<&Path> {
        match &self.call {
            ToolCall::Read { path, .. }
            | ToolCall::Edit { path, .. }
            | ToolCall::Write { path, .. }
            | ToolCall::NotebookEdit { path } => {
                Some(path.as_path()).filter(|path| !path.as_os_str().is_empty())
            }
            _ => None,
        }
    }
}
