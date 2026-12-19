use std::fs;
use std::path::PathBuf;

use crate::model::edits::{EditProposal, apply_edit};

impl EditProposal {
    /// Builds an edit proposal from an ACP `diff` content block (`path`, optional `oldText`,
    /// `newText`).
    ///
    /// When `old_text` is a snippet (as in `agy acp`'s `session/request_permission` for
    /// `edit_file`), reads the file from disk and applies the snippet replacement so the diff tab
    /// shows full-file context. Falls back to showing the snippet diff directly if the file cannot
    /// be read or the snippet does not match uniquely.
    pub fn from_acp_diff(path: PathBuf, old_text: Option<&str>, new_text: &str) -> Self {
        let disk = fs::read_to_string(&path).ok();
        match (old_text, disk.as_deref()) {
            // New file or whole-file write.
            (None, _) => EditProposal {
                path,
                original: disk,
                proposed: Ok(new_text.to_string()),
            },
            // Already full-file diff (old_text matches disk verbatim).
            (Some(old), Some(current)) if old == current => EditProposal {
                path,
                original: Some(current.to_string()),
                proposed: Ok(new_text.to_string()),
            },
            // Snippet replacement against current file on disk.
            (Some(old), Some(current)) => match apply_edit(current, old, new_text, false) {
                Ok(after) => EditProposal {
                    path,
                    original: Some(current.to_string()),
                    proposed: Ok(after),
                },
                Err(_) => EditProposal {
                    path,
                    original: Some(old.to_string()),
                    proposed: Ok(new_text.to_string()),
                },
            },
            // File not on disk; show raw diff strings.
            (Some(old), None) => EditProposal {
                path,
                original: Some(old.to_string()),
                proposed: Ok(new_text.to_string()),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acp_snippet_diff_expands_against_disk_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hello.txt");
        fs::write(&path, "line 1\nline 2\nline 3\n").unwrap();

        let prop = EditProposal::from_acp_diff(path.clone(), Some("line 2"), "line TWO");
        assert_eq!(prop.original.as_deref(), Some("line 1\nline 2\nline 3\n"));
        assert_eq!(prop.proposed.as_deref(), Ok("line 1\nline TWO\nline 3\n"));

        let created = EditProposal::from_acp_diff(dir.path().join("new.txt"), None, "brand new\n");
        assert_eq!(created.original, None);
        assert_eq!(created.proposed.as_deref(), Ok("brand new\n"));
    }
}
