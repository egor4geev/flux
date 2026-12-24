//! What the list shows: the places the filter lets through under the names of their files, and how
//! many there are.

use std::collections::HashSet;

use crate::api::NavTarget;
use crate::model::locations::{Entry, ListKind, LocationRow};
use flux_base::i18n::trn;

/// The rows with every word of `query` in their code, file or folder (whatever the case), in
/// order; each file's name goes before its first one.
pub fn entries(rows: &[LocationRow], query: &str) -> Vec<Entry> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut entries = Vec::with_capacity(rows.len() + 8);
    let mut file = None;
    for (index, row) in rows.iter().enumerate() {
        let text = format!("{}/{} {}", row.folder, row.file_name, row.text).to_lowercase();
        if !words.iter().all(|word| text.contains(word)) {
            continue;
        }
        if file != Some(&row.target.path) {
            file = Some(&row.target.path);
            entries.push(Entry::File(index));
        }
        entries.push(Entry::Place(index));
    }
    entries
}

/// "10 usages in 3 files", "2 definitions".
pub fn count(kind: &ListKind, rows: &[LocationRow]) -> String {
    match kind {
        ListKind::Definitions => trn(rows.len(), "{n} definition", "{n} definitions"),
        ListKind::Usages { .. } => format!(
            "{} {}",
            trn(rows.len(), "{n} usage", "{n} usages"),
            in_files(rows.iter().map(|row| &row.target))
        ),
    }
}

/// "in 3 files": the files these places are in.
pub(crate) fn in_files<'a>(targets: impl Iterator<Item = &'a NavTarget>) -> String {
    let files: HashSet<_> = targets.map(|target| &target.path).collect();
    trn(files.len(), "in {n} file", "in {n} files")
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_lsp::lsp_types::Range;

    fn row(folder: &str, file: &str, text: &str) -> LocationRow {
        LocationRow {
            target: NavTarget {
                path: std::path::Path::new(folder).join(file),
                range: Range::default(),
            },
            text: text.to_string(),
            symbol: 0..0,
            highlights: Vec::new(),
            line: 1,
            file_name: file.to_string(),
            folder: folder.to_string(),
        }
    }

    #[test]
    fn places_go_under_their_files_and_the_filter_drops_empty_ones() {
        let rows = [
            row("src/colors", "palette.rs", "pub struct Palette {"),
            row("src/colors", "palette.rs", "impl Palette {"),
            row("src", "theme.rs", "pub fn palette(&self) -> Palette {"),
        ];
        assert_eq!(
            entries(&rows, ""),
            [
                Entry::File(0),
                Entry::Place(0),
                Entry::Place(1),
                Entry::File(2),
                Entry::Place(2),
            ]
        );
        // The words may be in the code and in the file's name, in any case.
        assert_eq!(
            entries(&rows, "THEME fn"),
            [Entry::File(2), Entry::Place(2)]
        );
        // The first place of a file is out: its header names it by the next one.
        assert_eq!(entries(&rows, "impl"), [Entry::File(1), Entry::Place(1)]);
        assert_eq!(entries(&rows, "nowhere"), []);
    }

    #[test]
    fn the_count_names_places_and_files() {
        let rows = [
            row("src", "a.rs", "a"),
            row("src", "a.rs", "b"),
            row("src", "b.rs", "c"),
        ];
        let usages = ListKind::Usages { symbol: None };
        assert_eq!(count(&usages, &rows), "3 usages in 2 files");
        assert_eq!(count(&ListKind::Definitions, &rows[..1]), "1 definition");
    }
}
