//! A revision's text out of the repository.

use gpui::prelude::*;
use gpui::{Context, Task};

use crate::editor::ui::diff::RevisionText;
use crate::git::GitStore;

/// Larger files aren't compared (as the HEAD diff's limit).
const MAX_COMPARED_BYTES: usize = 4 * 1024 * 1024;

impl GitStore {
    /// A file's content at a revision of a repository, read once (one `git cat-file`): text, or why
    /// there is none.
    pub(in crate::editor::ui::diff) fn read_revision(
        &self,
        repo: usize,
        rev: &str,
        path: &str,
        cx: &mut Context<Self>,
    ) -> Task<RevisionText> {
        let (rev, path) = (rev.to_string(), path.to_string());
        let read = self.read(repo, cx, move |repo| {
            flux_git::BlobReader::new(repo).read(&rev, &path)
        });
        cx.background_spawn(async move { revision_text(read.await.ok().flatten()) })
    }
}

/// What a read of `rev:path` gives a comparison.
pub(in crate::editor::ui::diff) fn revision_text(content: Option<Vec<u8>>) -> RevisionText {
    match content {
        None => RevisionText::Missing,
        Some(content) if content.len() > MAX_COMPARED_BYTES || flux_git::is_binary(&content) => {
            RevisionText::Unreadable
        }
        Some(content) => RevisionText::Text(String::from_utf8_lossy(&content).as_ref().into()),
    }
}
