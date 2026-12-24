//! The rows of a list of places: the line's preview with its colors, the shortened path.

use std::collections::HashMap;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use flux_core::Rope;
use flux_core::text::{line_len, line_start};
use flux_lsp::position::Lines;
use flux_platform::paths::tilde;
use flux_syntax::{HighlightSpan, language_for_path};

use crate::api::NavTarget;
use crate::model::locations::LocationRow;
use crate::navigation::canonical;
use flux_base::api::CodeBlock;
use flux_base::markdown;

/// A row shows at most this many characters of its line; a long line is cut around the symbol.
const MAX_LINE_CHARS: usize = 120;

/// The syntax colors of this many files are worked out; the places after them are plain.
const MAX_COLORED_FILES: usize = 200;

/// A path longer than this is shortened in the middle.
const MAX_PATH_CHARS: usize = 44;

/// Rows for the places, in order: the file of `first` (the one the cursor is in) first, then by
/// path, line, and column. Lines come from `texts` (open documents, by canonical path — they may
/// have unsaved edits the server already knows), other files are read from disk; a file that
/// can't be read gives a row without code. `scopes` — the theme's ([`markdown::scopes`]), for the
/// syntax colors.
pub fn rows(
    targets: Vec<NavTarget>,
    texts: &HashMap<PathBuf, Rope>,
    root: Option<&Path>,
    first: Option<&Path>,
    scopes: &[String],
) -> Vec<LocationRow> {
    // Per file: the text is taken or read once, and its positions converted through one `Lines`.
    let mut index: HashMap<PathBuf, usize> = HashMap::new();
    let mut files: Vec<(PathBuf, Vec<NavTarget>)> = Vec::new();
    for target in targets {
        let path = canonical(&target.path);
        let at = *index.entry(path.clone()).or_insert_with(|| {
            files.push((path, Vec::new()));
            files.len() - 1
        });
        files[at].1.push(target);
    }
    let mut rows: Vec<(bool, String, LocationRow)> = Vec::new();
    for (file, (path, targets)) in files.into_iter().enumerate() {
        let read;
        let text = match texts.get(&path) {
            Some(text) => Some(text),
            None => {
                read = fs::read_to_string(&path)
                    .ok()
                    .map(|text| Rope::from_str(&text));
                read.as_ref()
            }
        };
        let lines = text.map(Lines::new);
        let colors = match text {
            Some(text) if file < MAX_COLORED_FILES => colors(text, &path, scopes),
            _ => Vec::new(),
        };
        // In the system's separators even for a path that couldn't be resolved (a file that isn't
        // there keeps the `/` it was joined with).
        let relative = flux_platform::PathStyle::NATIVE
            .native(&display_path(&path, root))
            .into_owned();
        let file_name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let folder = Path::new(&relative)
            .parent()
            .map(|folder| shorten(&folder.to_string_lossy(), MAX_PATH_CHARS))
            .unwrap_or_default();
        let elsewhere = first != Some(path.as_path());
        for target in targets {
            let row = match (text, &lines) {
                (Some(text), Some(lines)) => line_preview(text, lines, target, &colors),
                _ => LocationRow {
                    line: target.range.start.line as usize + 1,
                    target,
                    text: String::new(),
                    symbol: 0..0,
                    highlights: Vec::new(),
                    file_name: String::new(),
                    folder: String::new(),
                },
            };
            let row = LocationRow {
                file_name: file_name.clone(),
                folder: folder.clone(),
                ..row
            };
            rows.push((elsewhere, relative.clone(), row));
        }
    }
    rows.sort_by(|a, b| {
        let start = |row: &LocationRow| {
            (
                row.target.range.start.line,
                row.target.range.start.character,
            )
        };
        (a.0, &a.1, start(&a.2)).cmp(&(b.0, &b.1, start(&b.2)))
    });
    rows.into_iter().map(|(_, _, row)| row).collect()
}

/// The syntax colors of a file's lines; none for an unknown language or a huge file.
fn colors(text: &Rope, path: &Path, scopes: &[String]) -> Vec<Vec<HighlightSpan>> {
    let Some(language) = language_for_path(path) else {
        return Vec::new();
    };
    let mut code = CodeBlock {
        language: None,
        text: text.to_string(),
        highlights: Vec::new(),
    };
    markdown::highlight_code(&mut code, Some(language), scopes);
    code.highlights
}

/// The place's row: the line its range starts in, without the line break and indentation (cut
/// around the symbol if long), the symbol's characters within it (to the end of the line if the
/// range continues past it) and its colors. The file's name is the caller's.
fn line_preview(
    text: &Rope,
    lines: &Lines,
    target: NavTarget,
    colors: &[Vec<HighlightSpan>],
) -> LocationRow {
    let chars = lines.range_from_lsp(target.range);
    let line = text.char_to_line(chars.start);
    let start = line_start(text, line);
    let content: Vec<char> = text
        .slice(start..start + line_len(text, line))
        .chars()
        .collect();
    let indent = content.iter().take_while(|c| c.is_whitespace()).count();
    let symbol_start = (chars.start - start).max(indent) - indent;
    let symbol_end = (chars.end.min(start + content.len()) - start).max(indent) - indent;
    let content = &content[indent..];
    let symbol = symbol_start..symbol_end.max(symbol_start);
    let (text, cut) = cut(content, symbol.clone());
    // How far the cut moved the characters: the symbol's start is always in view.
    let shown = text.chars().count();
    let shift = |column: usize| (column + cut.start).saturating_sub(indent + symbol.start);
    let highlights = colors
        .get(line)
        .into_iter()
        .flatten()
        .map(|span| HighlightSpan {
            start: shift(span.start).min(shown),
            end: shift(span.end).min(shown),
            highlight: span.highlight,
        })
        .filter(|span| span.start < span.end)
        .collect();
    LocationRow {
        target,
        text,
        symbol: cut,
        highlights,
        line: line + 1,
        file_name: String::new(),
        folder: String::new(),
    }
}

/// At most `MAX_LINE_CHARS` characters of a long line, keeping the symbol in view: a cut edge is
/// marked with "…".
pub(in crate::model::locations) fn cut(
    line: &[char],
    symbol: Range<usize>,
) -> (String, Range<usize>) {
    if line.len() <= MAX_LINE_CHARS {
        return (line.iter().collect(), symbol);
    }
    // Some context before the symbol, the rest after it.
    let from = symbol
        .start
        .saturating_sub(MAX_LINE_CHARS / 4)
        .min(line.len() - MAX_LINE_CHARS);
    let to = from + MAX_LINE_CHARS;
    let mut text = String::new();
    let mut shift = from;
    if from > 0 {
        text.push('…');
        shift -= 1;
    }
    text.extend(&line[from..to]);
    if to < line.len() {
        text.push('…');
    }
    let clamp = |at: usize| (at.max(from).min(to)) - shift;
    (text, clamp(symbol.start)..clamp(symbol.end))
}

/// Relative to the project root; `~` outside it.
pub fn display_path(path: &Path, root: Option<&Path>) -> String {
    match root.and_then(|root| path.strip_prefix(root).ok()) {
        Some(relative) => relative.display().to_string(),
        None => tilde(path),
    }
}

/// "start…end": both the beginning of the path and the file name stay visible.
fn shorten(text: &str, max_chars: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars {
        return text.to_string();
    }
    let head = (max_chars - 1) / 3;
    let tail = max_chars - 1 - head;
    let mut short: String = chars[..head].iter().collect();
    short.push('…');
    short.extend(&chars[chars.len() - tail..]);
    short
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::locations::from_definition;
    use flux_lsp::lsp_types::{
        self, GotoDefinitionResponse, Location, LocationLink, Position, Uri,
    };
    use flux_lsp::position;

    fn range(line: u32, from: u32, to: u32) -> lsp_types::Range {
        lsp_types::Range::new(Position::new(line, from), Position::new(line, to))
    }

    fn uri(path: &str) -> Uri {
        position::uri_from_path(Path::new(path))
    }

    fn target(path: &str, line: u32, from: u32, to: u32) -> NavTarget {
        NavTarget {
            // The path the URI names: on Windows `/p/a.rs` is a file of the current drive.
            path: std::path::absolute(path).unwrap(),
            range: range(line, from, to),
        }
    }

    #[test]
    fn definition_responses_become_targets_without_duplicates() {
        let location = |line| Location::new(uri("/p/a.rs"), range(line, 3, 6));
        assert_eq!(
            from_definition(Some(GotoDefinitionResponse::Scalar(location(1)))),
            vec![target("/p/a.rs", 1, 3, 6)]
        );
        assert_eq!(
            from_definition(Some(GotoDefinitionResponse::Array(vec![
                location(1),
                location(1),
                location(4),
            ]))),
            vec![target("/p/a.rs", 1, 3, 6), target("/p/a.rs", 4, 3, 6)]
        );
        assert_eq!(from_definition(None), Vec::new());
    }

    #[test]
    fn links_point_at_the_name() {
        let link = LocationLink {
            origin_selection_range: None,
            target_uri: uri("/p/b.rs"),
            target_range: range(2, 0, 30),
            target_selection_range: range(2, 7, 10),
        };
        assert_eq!(
            from_definition(Some(GotoDefinitionResponse::Link(vec![link]))),
            vec![target("/p/b.rs", 2, 7, 10)]
        );
    }

    #[test]
    fn preview_drops_indentation_and_finds_the_symbol() {
        let text = Rope::from_str("fn main() {\n    let total = sum(1, 2);\n}\n");
        // `sum` is at line 1, columns 16..19.
        let place = target("/p/a.rs", 1, 16, 19);
        // `sum` is colored, and the indentation with the word after it.
        let span = |start, end| HighlightSpan {
            start,
            end,
            highlight: flux_syntax::Highlight(0),
        };
        let colors = [vec![], vec![span(0, 7), span(16, 19)]];
        let row = line_preview(&text, &Lines::new(&text), place, &colors);
        assert_eq!(row.line, 2);
        assert_eq!(row.text, "let total = sum(1, 2);");
        assert_eq!(row.symbol, 12..15);
        assert_eq!(&row.text[row.symbol.clone()], "sum");
        assert_eq!(row.highlights, [span(0, 3), span(12, 15)]);
    }

    #[test]
    fn preview_of_crlf_line_and_range_past_the_line() {
        let text = Rope::from_str("a\r\n  bc\r\nd");
        let range = lsp_types::Range::new(Position::new(1, 2), Position::new(2, 1));
        let place = NavTarget {
            path: PathBuf::from("/p/a.rs"),
            range,
        };
        let row = line_preview(&text, &Lines::new(&text), place, &[]);
        assert_eq!((row.line, row.text.as_str(), row.symbol), (2, "bc", 0..2));
    }

    #[test]
    fn long_lines_are_cut_around_the_symbol() {
        let line: Vec<char> = format!("{}needle{}", "x".repeat(200), "y".repeat(200))
            .chars()
            .collect();
        let (text, symbol) = cut(&line, 200..206);
        assert_eq!(text.chars().count(), MAX_LINE_CHARS + 2);
        assert!(text.starts_with('…') && text.ends_with('…'));
        let chars: Vec<char> = text.chars().collect();
        assert_eq!(chars[symbol].iter().collect::<String>(), "needle");
        // A short line stays as it is.
        let short: Vec<char> = "let a = 1;".chars().collect();
        assert_eq!(cut(&short, 4..5), ("let a = 1;".to_string(), 4..5));
        // The symbol near the end of a long line: the cut keeps the end.
        let (text, symbol) = cut(&line, 395..400);
        assert!(!text.ends_with('…'));
        let chars: Vec<char> = text.chars().collect();
        assert_eq!(chars[symbol].iter().collect::<String>(), "yyyyy");
    }

    #[test]
    fn rows_come_from_open_texts_and_disk_in_order() {
        let dir = std::env::temp_dir().join(format!("flux-locations-{}", std::process::id()));
        fs::create_dir_all(dir.join("src")).unwrap();
        let dir = canonical(&dir);
        let open = dir.join("src/main.rs");
        let other = dir.join("src/lib.rs");
        fs::write(&open, "on disk\n").unwrap();
        fs::write(&other, "pub fn sum() {}\n\nfn x() { sum(); }\n").unwrap();
        let mut texts = HashMap::new();
        // The open document has unsaved text: rows show it, not the disk.
        texts.insert(open.clone(), Rope::from_str("fn main() { sum(); }\n"));
        let targets = vec![
            NavTarget {
                path: other.clone(),
                range: range(2, 9, 12),
            },
            NavTarget {
                path: other.clone(),
                range: range(0, 7, 10),
            },
            NavTarget {
                path: open.clone(),
                range: range(0, 12, 15),
            },
            NavTarget {
                path: dir.join("src/missing.rs"),
                range: range(4, 0, 3),
            },
        ];
        let rows = rows(targets, &texts, Some(&dir), Some(&other), &[]);
        let summary: Vec<(&str, &str, usize, &str)> = rows
            .iter()
            .map(|row| {
                let (folder, name) = (row.folder.as_str(), row.file_name.as_str());
                (folder, name, row.line, row.text.as_str())
            })
            .collect();
        assert_eq!(
            summary,
            vec![
                // The file the cursor is in goes first, by line.
                ("src", "lib.rs", 1, "pub fn sum() {}"),
                ("src", "lib.rs", 3, "fn x() { sum(); }"),
                ("src", "main.rs", 1, "fn main() { sum(); }"),
                ("src", "missing.rs", 5, ""),
            ]
        );
        assert_eq!(&rows[0].text[rows[0].symbol.clone()], "sum");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn long_paths_are_shortened_in_the_middle() {
        assert_eq!(shorten("src/main.rs", 44), "src/main.rs");
        let short = shorten("flux-app/src/very/deep/directory/structure/file.rs", 30);
        assert_eq!(short.chars().count(), 30);
        assert!(short.starts_with("flux-app/") && short.ends_with("structure/file.rs"));
    }
}
