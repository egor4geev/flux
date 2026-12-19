//! Applying a server's edits on disk: a file that isn't open.

use std::io;
use std::path::Path;

use flux_core::{Document, EditKind, Transaction};
use flux_lsp::lsp_types::TextEdit;

use crate::editor::model::rename::document_edits;
use crate::i18n::tr;

/// Applies edit batches to a file that isn't open: read, edit, atomic write.
pub(crate) fn apply_to_file(path: &Path, batches: &[Vec<TextEdit>]) -> io::Result<()> {
    if !path.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            tr("file not found"),
        ));
    }
    let mut document = Document::open(path)?;
    let changes = document_edits(document.text(), batches, document.line_ending())
        .into_iter()
        .map(|(range, text)| (range.start, range.end, Some(text)));
    let transaction = Transaction::change(document.text(), changes);
    document.apply(transaction, EditKind::Other);
    document.save()
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_lsp::lsp_types::{self, Position};
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("flux-rename-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn edit(line: u32, from: u32, to: u32, text: &str) -> TextEdit {
        TextEdit::new(
            lsp_types::Range::new(Position::new(line, from), Position::new(line, to)),
            text.to_string(),
        )
    }

    #[test]
    fn edits_are_written_to_files_that_are_not_open() {
        let dir = temp_dir("write");
        let path = dir.join("lib.rs");
        std::fs::write(&path, "pub fn total() {}\n\nfn x() { total(); }\n").unwrap();
        // The server's edits all refer to the original text, in any order.
        let edits = vec![vec![edit(2, 9, 14, "sum"), edit(0, 7, 12, "sum")]];
        apply_to_file(&path, &edits).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "pub fn sum() {}\n\nfn x() { sum(); }\n"
        );
        // A missing file is an error, not a new file.
        let missing = dir.join("missing.rs");
        assert!(apply_to_file(&missing, &edits).is_err());
        assert!(!missing.exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn crlf_files_keep_their_line_endings() {
        let dir = temp_dir("crlf");
        let path = dir.join("main.go");
        std::fs::write(&path, "func total() {}\r\ntotal()\r\n").unwrap();
        // The server's line breaks are `\n`: the file keeps its `\r\n`.
        let edits = vec![vec![
            edit(0, 5, 10, "sum"),
            edit(0, 14, 14, "\n\treturn\n"),
            edit(1, 0, 5, "sum"),
        ]];
        apply_to_file(&path, &edits).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "func sum() {\r\n\treturn\r\n}\r\nsum()\r\n"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
