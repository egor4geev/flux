//! Grouping a server's rename edits by file and formatting the result summary.

use std::io;
use std::path::PathBuf;

use flux_lsp::lsp_types::TextEdit;

use crate::editor::navigation::canonical;
use crate::i18n::{trf, trn};

/// A file may come several times (`documentChanges`), each batch of edits relative to the text
/// after the previous ones: the batches are grouped per file, in order.
pub fn group_by_file(files: Vec<(PathBuf, Vec<TextEdit>)>) -> Vec<(PathBuf, Vec<Vec<TextEdit>>)> {
    let mut grouped: Vec<(PathBuf, PathBuf, Vec<Vec<TextEdit>>)> = Vec::new();
    for (path, edits) in files {
        let key = canonical(&path);
        match grouped.iter_mut().find(|(_, other, _)| *other == key) {
            Some((_, _, batches)) => batches.push(edits),
            None => grouped.push((path, key, vec![edits])),
        }
    }
    grouped
        .into_iter()
        .map(|(path, _, batches)| (path, batches))
        .collect()
}

/// "Renamed in 3 files", with the files that couldn't be written.
pub fn summary(changed: usize, written: &[(PathBuf, io::Result<()>)]) -> String {
    let renamed = trf(
        "Renamed {0}",
        &[&trn(changed, "in {n} file", "in {n} files")],
    );
    let failed: Vec<String> = written
        .iter()
        .filter_map(|(path, result)| {
            let error = result.as_ref().err()?;
            let name = path.file_name().map_or_else(
                || path.display().to_string(),
                |n| n.to_string_lossy().into(),
            );
            Some(format!("{name}: {error}"))
        })
        .collect();
    if failed.is_empty() {
        renamed
    } else {
        trf("{0}; not written: {1}", &[&renamed, &failed.join(", ")])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_lsp::lsp_types::{self, Position};

    fn edit(line: u32, from: u32, to: u32, text: &str) -> TextEdit {
        TextEdit::new(
            lsp_types::Range::new(Position::new(line, from), Position::new(line, to)),
            text.to_string(),
        )
    }

    #[test]
    fn edits_of_one_file_are_grouped_in_order() {
        let files = vec![
            (PathBuf::from("/p/a.rs"), vec![edit(0, 0, 0, "1")]),
            (PathBuf::from("/p/b.rs"), vec![edit(0, 0, 0, "2")]),
            (PathBuf::from("/p/a.rs"), vec![edit(0, 0, 0, "3")]),
        ];
        let grouped = group_by_file(files);
        let summary: Vec<(&str, Vec<&str>)> = grouped
            .iter()
            .map(|(path, batches)| {
                let texts = batches.iter().map(|b| b[0].new_text.as_str()).collect();
                (path.to_str().unwrap(), texts)
            })
            .collect();
        assert_eq!(
            summary,
            vec![("/p/a.rs", vec!["1", "3"]), ("/p/b.rs", vec!["2"])]
        );
    }

    #[test]
    fn summary_counts_files_and_lists_failures() {
        assert_eq!(summary(1, &[]), "Renamed in 1 file");
        let written = vec![
            (PathBuf::from("/p/a.rs"), Ok(())),
            (
                PathBuf::from("/p/b.rs"),
                Err(io::Error::new(io::ErrorKind::PermissionDenied, "denied")),
            ),
        ];
        assert_eq!(
            summary(3, &written),
            "Renamed in 3 files; not written: b.rs: denied"
        );
    }
}
