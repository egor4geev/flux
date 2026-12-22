use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};

use flux_search::{FileMatches, LineMatch};

#[cfg(doc)]
use crate::base::motion;
use crate::search::model::project_search::{FileHit, Heading, Pick, Row};
use crate::workspace::Location;

/// Where the rows of the matches of the file `path` are in `rows` — `None` when it is collapsed
/// or gone ([`motion::Disclosure::rows_changed`]).
pub(in crate::search) fn rows_of_file(
    rows: &[Row],
    results: &[FileMatches],
    path: &Path,
) -> Option<Range<usize>> {
    let header = rows
        .iter()
        .position(|row| matches!(*row, Row::File(file) if results[file].path == *path))?;
    let Row::File(file) = rows[header] else {
        return None;
    };
    let start = header + 1;
    let count = rows[start..]
        .iter()
        .take_while(|row| matches!(**row, Row::Line { file: of, .. } if of == file))
        .count();
    (count > 0).then_some(start..start + count)
}

// --- Pure logic ---

/// Counts and inserts a batch on the UI thread before rebuilding the list.
pub(in crate::search) fn add_files(
    results: &mut Vec<FileMatches>,
    found: &mut (usize, usize),
    files: Vec<FileMatches>,
) {
    for file in files {
        found.0 += match_count(&file);
        found.1 += 1;
        insert_sorted(results, file);
    }
}

/// Inserts a file in path order; returns its position.
fn insert_sorted(results: &mut Vec<FileMatches>, file: FileMatches) -> usize {
    let index = results.partition_point(|other| other.path < file.path);
    results.insert(index, file);
    index
}

/// A flat list: each file's header followed by its lines with matches, unless the file is
/// collapsed.
fn flatten(results: &[FileMatches], collapsed: &HashSet<PathBuf>) -> Vec<Row> {
    results
        .iter()
        .enumerate()
        .flat_map(|(file, matches)| {
            let lines = if collapsed.contains(&matches.path) {
                0
            } else {
                matches.lines.len()
            };
            std::iter::once(Row::File(file))
                .chain((0..lines).map(move |line| Row::Line { file, line }))
        })
        .collect()
}

/// The list: when files were found by name, their heading and rows (with «N more files» when there
/// are more), then the text's heading — with a note while no text has been found — and the text
/// found; otherwise just the text found.
pub(in crate::search) fn layout(
    named: usize,
    more: bool,
    results: &[FileMatches],
    collapsed: &HashSet<PathBuf>,
) -> Vec<Row> {
    if named == 0 {
        return flatten(results, collapsed);
    }
    let mut rows = vec![Row::Heading(Heading::Files)];
    rows.extend((0..named).map(Row::NamedFile));
    if more {
        rows.push(Row::MoreFiles);
    }
    rows.push(Row::Heading(Heading::Text));
    if results.is_empty() {
        rows.push(Row::TextNote);
    }
    rows.extend(flatten(results, collapsed));
    rows
}

/// A row the keys and the mouse select: a file found by name, «N more files», a line with matches.
fn selectable(row: Row) -> bool {
    matches!(row, Row::NamedFile(_) | Row::MoreFiles | Row::Line { .. })
}

/// The next (`forward`) or previous row that can be selected relative to `from`; with no selection,
/// the first one in the list. Headings, file headers and notes are skipped; at the edge of the
/// list, `None` (the selection stays).
pub(in crate::search) fn next_selectable_row(
    rows: &[Row],
    from: Option<usize>,
    forward: bool,
) -> Option<usize> {
    let is_selectable = |index: &usize| selectable(rows[*index]);
    match (from, forward) {
        (None, _) => (0..rows.len()).find(is_selectable),
        (Some(from), true) => (from + 1..rows.len()).find(is_selectable),
        (Some(from), false) => (0..from.min(rows.len())).rev().find(is_selectable),
    }
}

/// Up to `steps` steps through the rows that can be selected from `from`; at the edge of the list,
/// the outermost one. `None` means there is nowhere to step (the selection stays).
pub(in crate::search) fn step_rows(
    rows: &[Row],
    from: Option<usize>,
    forward: bool,
    steps: usize,
) -> Option<usize> {
    let mut current = from;
    let mut moved = None;
    for _ in 0..steps.max(1) {
        match next_selectable_row(rows, current, forward) {
            Some(next) => {
                current = Some(next);
                moved = Some(next);
            }
            None => break,
        }
        if from.is_none() {
            break;
        }
    }
    moved
}

/// Identifies the selected result on the UI thread before the rows change.
pub(in crate::search) fn picked(
    rows: &[Row],
    selected: Option<usize>,
    results: &[FileMatches],
    hits: &[FileHit],
) -> Option<Pick> {
    match *rows.get(selected?)? {
        Row::Line { file, line } => Some(Pick::Line(results[file].path.clone(), line)),
        Row::NamedFile(hit) => Some(Pick::Named(hits[hit].path.clone())),
        Row::MoreFiles => Some(Pick::More),
        Row::Heading(_) | Row::TextNote | Row::File(_) => None,
    }
}

/// Finds the picked result on the UI thread after rebuilding the rows.
pub(in crate::search) fn row_of_pick(
    rows: &[Row],
    results: &[FileMatches],
    hits: &[FileHit],
    pick: &Pick,
) -> Option<usize> {
    rows.iter().position(|row| match (*row, pick) {
        (Row::Line { file, line }, Pick::Line(path, picked)) => {
            line == *picked && results[file].path == *path
        }
        (Row::NamedFile(hit), Pick::Named(path)) => hits[hit].path == *path,
        (Row::MoreFiles, Pick::More) => true,
        _ => false,
    })
}

/// Returns the selected text match for the preview header on the UI thread.
pub(in crate::search) fn selected_match(
    rows: &[Row],
    selected: Option<usize>,
) -> Option<(usize, usize)> {
    match rows.get(selected?)? {
        Row::Line { file, line } => Some((*file, *line)),
        _ => None,
    }
}

/// The list row of the file found by name `hit`, if it is shown.
pub(in crate::search) fn row_of_named(rows: &[Row], hit: usize) -> Option<usize> {
    rows.iter().position(|row| *row == Row::NamedFile(hit))
}

/// Where the selection goes from a collapsed file `file`: to the first row after its header that
/// can be selected, or, if there is nothing below, to the last one before it.
pub(in crate::search) fn fallback_row(rows: &[Row], file: usize) -> Option<usize> {
    let header = rows.iter().position(|row| *row == Row::File(file))?;
    next_selectable_row(rows, Some(header), true)
        .or_else(|| next_selectable_row(rows, Some(header), false))
}

/// The number of matches in a file.
pub(in crate::search) fn match_count(file: &FileMatches) -> usize {
    file.lines.iter().map(|line| line.ranges.len().max(1)).sum()
}

/// The number (from one) of the first match in line `line` of file `file` among all those found: "3
/// of 72" in the preview; counted the same way as the total counter (`match_count`).
pub(in crate::search) fn match_ordinal(results: &[FileMatches], file: usize, line: usize) -> usize {
    let before_files: usize = results[..file].iter().map(match_count).sum();
    let before_lines: usize = results[file].lines[..line]
        .iter()
        .map(|line| line.ranges.len().max(1))
        .sum();
    before_files + before_lines + 1
}

/// The file's matches for the preview, in order, as (line, columns in characters of the real line),
/// and the number of the current one: the first match in line `selected`.
pub(in crate::search) fn preview_matches(
    file: &FileMatches,
    selected: usize,
) -> (Vec<(usize, Range<usize>)>, Option<usize>) {
    let mut matches = Vec::new();
    let mut active = None;
    for (index, found) in file.lines.iter().enumerate() {
        for (i, range) in found.ranges.iter().enumerate() {
            if index == selected && i == 0 {
                active = Some(matches.len());
            }
            let start = found.column_offset + range.start;
            let end = found.column_offset + range.end;
            matches.push((found.line, start..end));
        }
    }
    (matches, active)
}

/// Where to jump for a match row: to the first match in it.
pub(in crate::search) fn location_for(root: &Path, file: &FileMatches, line: usize) -> Location {
    let found = &file.lines[line];
    let first = found.ranges.first().cloned().unwrap_or(0..0);
    Location {
        path: root.join(&file.path),
        line: found.line,
        start: found.column_offset + first.start,
        end: found.column_offset + first.end,
    }
}

/// The match line for display: no leading indentation, tabs replaced with spaces, and the start of
/// the line cut off by the window prefixed with "…". Matches are byte ranges in this line.
pub(in crate::search) fn display_text(found: &LineMatch) -> (String, Vec<Range<usize>>) {
    let indent = found.text.chars().take_while(|c| c.is_whitespace()).count();
    // Indentation is trimmed only up to the first match: the search may have matched the spaces
    // themselves.
    let skip = found.ranges.first().map_or(indent, |r| indent.min(r.start));
    let ellipsis = found.column_offset > 0;
    let mut text = String::with_capacity(found.text.len() + 3);
    if ellipsis {
        text.push('…');
    }
    let shift = usize::from(ellipsis);
    text.extend(
        found
            .text
            .chars()
            .skip(skip)
            .map(|c| if c == '\t' { ' ' } else { c }),
    );
    let ranges = found.ranges.iter().filter_map(|range| {
        let start = range.start.saturating_sub(skip) + shift;
        let end = range.end.saturating_sub(skip) + shift;
        (start < end).then_some(start..end)
    });
    let ranges = char_ranges_to_bytes(&text, ranges);
    (text, ranges)
}

/// Character ranges → byte ranges; ranges past the end of the line are clipped, empty ones are
/// dropped.
fn char_ranges_to_bytes(
    text: &str,
    ranges: impl IntoIterator<Item = Range<usize>>,
) -> Vec<Range<usize>> {
    let offsets: Vec<usize> = text
        .char_indices()
        .map(|(byte, _)| byte)
        .chain([text.len()])
        .collect();
    let last = offsets.len() - 1;
    ranges
        .into_iter()
        .map(|range| offsets[range.start.min(last)]..offsets[range.end.min(last)])
        .filter(|range| range.start < range.end)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A range without the `a..b` literal, for single-element arrays (clippy takes that for a
    /// mistake).
    fn span(start: usize, end: usize) -> Range<usize> {
        start..end
    }

    /// The list row with the matches of line `line` of file `file`, if it is visible.
    fn row_of(rows: &[Row], file: usize, line: usize) -> Option<usize> {
        rows.iter().position(|row| *row == Row::Line { file, line })
    }

    fn line(line: usize, text: &str, ranges: &[Range<usize>]) -> LineMatch {
        LineMatch {
            line,
            text: text.into(),
            column_offset: 0,
            ranges: ranges.to_vec(),
        }
    }

    fn file(path: &str, lines: usize) -> FileMatches {
        FileMatches {
            path: PathBuf::from(path),
            lines: (0..lines).map(|n| line(n, "x", &[span(0, 1)])).collect(),
        }
    }

    fn expanded() -> HashSet<PathBuf> {
        HashSet::new()
    }

    #[test]
    fn a_batch_preserves_the_picked_line_by_path() {
        let mut results = vec![file("b.rs", 2)];
        let mut found = (2, 1);
        let rows = layout(0, false, &results, &expanded());
        let pick = picked(&rows, Some(2), &results, &[]).unwrap();
        add_files(
            &mut results,
            &mut found,
            vec![file("c.rs", 1), file("a.rs", 2)],
        );
        assert_eq!(found, (5, 3));
        let rows = layout(0, false, &results, &expanded());
        let selected = row_of_pick(&rows, &results, &[], &pick);
        assert_eq!(selected, Some(5));
        assert_eq!(selected_match(&rows, selected), Some((1, 1)));
        let path = Path::new("b.rs");
        assert_eq!(rows_of_file(&rows, &results, path), Some(4..6));
        let rows = layout(0, false, &results, &HashSet::from([path.to_owned()]));
        assert_eq!(rows_of_file(&rows, &results, path), None);
        assert_eq!(row_of_pick(&rows, &results, &[], &pick), None);
    }

    #[test]
    fn a_named_pick_follows_the_path_and_more_disappears_on_expansion() {
        let mut hits = ["a.rs", "b.rs"].map(|path| FileHit {
            path: path.into(),
            positions: Vec::new(),
        });
        let rows = layout(2, true, &[], &expanded());
        assert_eq!(picked(&rows, Some(0), &[], &hits), None);
        let pick = picked(&rows, Some(1), &[], &hits).unwrap();
        let more = picked(&rows, Some(3), &[], &hits).unwrap();
        assert_eq!(row_of_pick(&rows, &[], &hits, &more), Some(3));
        hits.swap(0, 1);
        let rows = layout(2, false, &[], &expanded());
        assert_eq!(row_of_pick(&rows, &[], &hits, &pick), Some(2));
        assert_eq!(row_of_pick(&rows, &[], &hits, &more), None);
        assert_eq!(selected_match(&rows, Some(2)), None);
    }

    #[test]
    fn files_are_kept_in_path_order() {
        let mut results = Vec::new();
        for path in ["src/b.rs", "Cargo.toml", "src/a.rs", "README.md"] {
            insert_sorted(&mut results, file(path, 1));
        }
        let paths: Vec<_> = results.iter().map(|f| f.path.to_str().unwrap()).collect();
        assert_eq!(paths, ["Cargo.toml", "README.md", "src/a.rs", "src/b.rs"]);
        // A directory is compared by components: `src/x` comes before `src.rs`.
        let mut results = Vec::new();
        insert_sorted(&mut results, file("src.rs", 1));
        assert_eq!(insert_sorted(&mut results, file("src/x.rs", 1)), 0);
    }

    #[test]
    fn rows_are_headers_followed_by_lines() {
        let rows = flatten(&[file("a.rs", 2), file("b.rs", 1)], &expanded());
        assert_eq!(
            rows,
            [
                Row::File(0),
                Row::Line { file: 0, line: 0 },
                Row::Line { file: 0, line: 1 },
                Row::File(1),
                Row::Line { file: 1, line: 0 },
            ]
        );
    }

    #[test]
    fn collapsed_files_show_only_their_headers() {
        let collapsed = HashSet::from([PathBuf::from("a.rs")]);
        let rows = flatten(&[file("a.rs", 2), file("b.rs", 1)], &collapsed);
        assert_eq!(
            rows,
            [Row::File(0), Row::File(1), Row::Line { file: 1, line: 0 }]
        );
        // The arrows skip past a collapsed file.
        assert_eq!(next_selectable_row(&rows, None, true), Some(2));
        assert_eq!(next_selectable_row(&rows, Some(2), false), None);
    }

    #[test]
    fn selection_skips_headers_and_stops_at_the_edges() {
        let rows = flatten(&[file("a.rs", 2), file("b.rs", 1)], &expanded());
        assert_eq!(next_selectable_row(&rows, None, true), Some(1));
        assert_eq!(next_selectable_row(&rows, None, false), Some(1));
        assert_eq!(next_selectable_row(&rows, Some(1), true), Some(2));
        assert_eq!(next_selectable_row(&rows, Some(2), true), Some(4));
        assert_eq!(next_selectable_row(&rows, Some(4), true), None);
        assert_eq!(next_selectable_row(&rows, Some(4), false), Some(2));
        assert_eq!(next_selectable_row(&rows, Some(1), false), None);
        assert_eq!(next_selectable_row(&[], None, true), None);
    }

    #[test]
    fn pages_step_over_matches_and_stop_at_the_edges() {
        // Rows: 0 is a.rs, 1..=4 are its lines, 5 is b.rs, 6..=8 are its lines.
        let rows = flatten(&[file("a.rs", 4), file("b.rs", 3)], &expanded());
        assert_eq!(step_rows(&rows, Some(1), true, 3), Some(4));
        assert_eq!(step_rows(&rows, Some(1), true, 4), Some(6));
        assert_eq!(step_rows(&rows, Some(2), true, 10), Some(8));
        assert_eq!(step_rows(&rows, Some(7), false, 10), Some(1));
        assert_eq!(step_rows(&rows, Some(8), true, 10), None);
        // With no selection, the first match, however many steps are requested.
        assert_eq!(step_rows(&rows, None, true, 10), Some(1));
        assert_eq!(step_rows(&[], None, true, 10), None);
    }

    #[test]
    fn collapsing_the_selected_file_moves_the_selection() {
        let results = [file("a.rs", 2), file("b.rs", 1), file("c.rs", 1)];
        // b.rs is collapsed: the selection moves to the first match below, in c.rs.
        let collapsed = HashSet::from([PathBuf::from("b.rs")]);
        let rows = flatten(&results, &collapsed);
        assert_eq!(fallback_row(&rows, 1), row_of(&rows, 2, 0));
        // The last file is collapsed: there is nothing below, so the selection goes to the last
        // match above.
        let collapsed = HashSet::from([PathBuf::from("c.rs")]);
        let rows = flatten(&results, &collapsed);
        assert_eq!(fallback_row(&rows, 2), row_of(&rows, 1, 0));
        // Everything is collapsed: there is no selection.
        let collapsed: HashSet<_> = ["a.rs", "b.rs", "c.rs"].map(PathBuf::from).into();
        let rows = flatten(&results, &collapsed);
        assert_eq!(fallback_row(&rows, 0), None);
        assert_eq!(row_of(&rows, 0, 0), None);
    }

    #[test]
    fn preview_marks_every_match_and_the_selected_one() {
        let mut found = file("a.rs", 0);
        found.lines = vec![
            line(3, "foo foo", &[span(0, 3), span(4, 7)]),
            LineMatch {
                line: 9,
                text: "foo".into(),
                column_offset: 100,
                ranges: vec![span(0, 3)],
            },
        ];
        let (matches, active) = preview_matches(&found, 1);
        assert_eq!(
            matches,
            [(3, span(0, 3)), (3, span(4, 7)), (9, span(100, 103))]
        );
        assert_eq!(active, Some(2));
        // The current one is the first match of the selected line.
        assert_eq!(preview_matches(&found, 0).1, Some(0));
    }

    #[test]
    fn ordinal_counts_matches_before_the_line() {
        let mut first = file("a.rs", 0);
        first.lines = vec![
            line(0, "aa", &[span(0, 1), span(1, 2)]),
            line(5, "a", &[span(0, 1)]),
        ];
        let results = [first, file("b.rs", 3)];
        assert_eq!(match_ordinal(&results, 0, 0), 1);
        assert_eq!(match_ordinal(&results, 0, 1), 3);
        assert_eq!(match_ordinal(&results, 1, 2), 6);
    }

    #[test]
    fn location_points_at_the_first_match_in_the_real_line() {
        let mut found = file("src/main.rs", 0);
        found.lines.push(LineMatch {
            line: 41,
            text: "abc".into(),
            column_offset: 100,
            ranges: vec![3..5, 7..8],
        });
        let location = location_for(Path::new("/p"), &found, 0);
        assert_eq!(
            location,
            Location {
                path: PathBuf::from("/p/src/main.rs"),
                line: 41,
                start: 103,
                end: 105,
            }
        );
    }

    #[test]
    fn display_text_drops_indent_and_keeps_matches_aligned() {
        // "    let ы = foo;": matches "ы" (characters 8..9) and "foo" (12..15).
        let (text, ranges) = display_text(&line(0, "    let ы = foo;", &[8..9, 12..15]));
        assert_eq!(text, "let ы = foo;");
        assert_eq!(ranges, [4..6, 9..12]);
        assert_eq!(&text[ranges[1].clone()], "foo");
        // Tabs become spaces; the length in characters is the same.
        let (text, ranges) = display_text(&line(0, "\tx\ty", &[span(3, 4)]));
        assert_eq!(text, "x y");
        assert_eq!(&text[ranges[0].clone()], "y");
        // The search was for the spaces themselves: the indentation is trimmed only up to the
        // match.
        let (text, ranges) = display_text(&line(0, "    x", &[span(2, 4)]));
        assert_eq!(text, "  x");
        assert_eq!(ranges, [span(0, 2)]);
    }

    #[test]
    fn cut_line_start_gets_an_ellipsis() {
        let mut found = line(0, "abc foo", &[span(4, 7)]);
        found.column_offset = 120;
        let (text, ranges) = display_text(&found);
        assert_eq!(text, "…abc foo");
        assert_eq!(&text[ranges[0].clone()], "foo");
    }

    #[test]
    fn char_ranges_are_clipped_to_the_text() {
        assert_eq!(char_ranges_to_bytes("ab", [1..9, 5..6, 0..0]), [span(1, 2)]);
        assert_eq!(char_ranges_to_bytes("ыы", [span(1, 2)]), [span(2, 4)]);
    }

    #[test]
    fn files_by_name_come_first_under_their_heading_then_the_text() {
        let results = [file("README.md", 2)];
        let rows = layout(2, true, &results, &expanded());
        assert_eq!(
            rows,
            [
                Row::Heading(Heading::Files),
                Row::NamedFile(0),
                Row::NamedFile(1),
                Row::MoreFiles,
                Row::Heading(Heading::Text),
                Row::File(0),
                Row::Line { file: 0, line: 0 },
                Row::Line { file: 0, line: 1 },
            ]
        );
        // No text yet (or none at all): a note under the text's heading.
        assert_eq!(
            layout(1, false, &[], &expanded()),
            [
                Row::Heading(Heading::Files),
                Row::NamedFile(0),
                Row::Heading(Heading::Text),
                Row::TextNote,
            ]
        );
        // No files by name: the text alone, as before part 10.4.
        assert_eq!(
            layout(0, false, &results, &expanded()),
            flatten(&results, &expanded())
        );
        assert!(layout(0, false, &[], &expanded()).is_empty());
    }

    #[test]
    fn selection_flows_from_the_files_into_the_matches() {
        let rows = layout(2, true, &[file("a.rs", 2)], &expanded());
        // The first row to pick is the best file by name: ↵ right away opens it.
        assert_eq!(next_selectable_row(&rows, None, true), Some(1));
        assert_eq!(next_selectable_row(&rows, Some(1), true), Some(2));
        // «N more files», then over the heading and the file header to the first match.
        assert_eq!(next_selectable_row(&rows, Some(2), true), Some(3));
        assert_eq!(next_selectable_row(&rows, Some(3), true), Some(6));
        assert_eq!(next_selectable_row(&rows, Some(6), false), Some(3));
        assert_eq!(next_selectable_row(&rows, Some(1), false), None);
        // A page goes through both groups.
        assert_eq!(step_rows(&rows, Some(1), true, 4), Some(7));
        assert_eq!(step_rows(&rows, Some(7), false, 10), Some(1));
        // Only the note under the text: the files stay selectable, the note doesn't.
        let rows = layout(1, false, &[], &expanded());
        assert_eq!(next_selectable_row(&rows, Some(1), true), None);
        assert_eq!(row_of_named(&rows, 0), Some(1));
        assert_eq!(row_of_named(&rows, 1), None);
    }

    #[test]
    fn collapsing_the_last_text_file_moves_the_selection_up_to_the_files() {
        let mut collapsed = HashSet::new();
        collapsed.insert(PathBuf::from("a.rs"));
        let rows = layout(1, false, &[file("a.rs", 1)], &collapsed);
        // The file's lines are hidden: nothing below its header, so the selection goes up.
        assert_eq!(fallback_row(&rows, 0), Some(1));
    }
}
