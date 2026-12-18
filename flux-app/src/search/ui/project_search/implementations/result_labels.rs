use std::path::Path;

use gpui::SharedString;

use crate::i18n::{tr, trf, trn};
use crate::search::ui::project_search::Status;

/// A file found by name for its row: the name and the directory (without the last `/`), each with
/// its matched characters (`positions` are `char` indices into the whole path).
pub(in crate::search::ui::project_search) fn split_named(
    path: &str,
    positions: &[usize],
) -> (String, Vec<usize>, String, Vec<usize>) {
    let (dir, name) = match path.rfind('/') {
        Some(slash) => (&path[..slash], &path[slash + 1..]),
        None => ("", path),
    };
    let dir_chars = dir.chars().count();
    let name_start = path.chars().count() - name.chars().count();
    let name_positions = positions
        .iter()
        .filter_map(|&p| p.checked_sub(name_start))
        .collect();
    let dir_positions = positions
        .iter()
        .copied()
        .filter(|&p| p < dir_chars)
        .collect();
    // The folder in the system's separators (one character for one: the positions hold).
    (
        name.to_string(),
        name_positions,
        flux_platform::PathStyle::NATIVE.native(dir).into_owned(),
        dir_positions,
    )
}

/// The file name and directory (relative, `/`-separated) for the header.
pub(in crate::search::ui::project_search) fn split_path(path: &Path) -> (String, String) {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let dir = path
        .parent()
        .map(|dir| {
            dir.components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/")
        })
        .unwrap_or_default();
    (name, dir)
}

/// The status text and the error flag. `found` holds the matches and files that arrived during the
/// search.
pub(in crate::search::ui::project_search) fn status_text(
    status: &Status,
    found: (usize, usize),
) -> (SharedString, bool) {
    let text = match status {
        Status::Idle => String::new(),
        Status::NoRoot => trf(
            "No project folder — open one with {0}",
            &[&crate::base::keymap::shortcut("workspace::Open", "cmd-o")],
        ),
        Status::Searching if found.0 == 0 => tr("Searching…").into(),
        Status::Searching => trf("Searching… {0}", &[&results_label(found.0, found.1)]),
        Status::Done(summary) if summary.matches == 0 => tr("No results").into(),
        Status::Done(summary) if summary.truncated => trn(
            summary.matches,
            "Stopped at {n} result",
            "Stopped at {n} results",
        ),
        Status::Done(summary) => results_label(summary.matches, summary.files_matched),
        Status::Error(message) => return (message.clone().into(), true),
    };
    (text.into(), false)
}

/// «3 results in 2 files», «1 result in 1 file».
fn results_label(matches: usize, files: usize) -> String {
    format!(
        "{} {}",
        trn(matches, "{n} result", "{n} results"),
        trn(files, "in {n} file", "in {n} files")
    )
}

/// The query for the explanations: a single line, shortened if it is long.
pub(in crate::search::ui::project_search) fn single_line_label(query: &str) -> String {
    const MAX_CHARS: usize = 60;
    let line = query.lines().next().unwrap_or_default();
    if line.chars().count() <= MAX_CHARS {
        return line.to_string();
    }
    let mut short: String = line.chars().take(MAX_CHARS - 1).collect();
    short.push('…');
    short
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_search::GrepSummary;

    #[test]
    fn status_describes_the_search() {
        let done = |matches, files_matched, truncated| {
            Status::Done(GrepSummary {
                matches,
                files_matched,
                truncated,
                ..Default::default()
            })
        };
        let text = |status: &Status, found| status_text(status, found).0.to_string();
        assert_eq!(text(&Status::Idle, (0, 0)), "");
        assert_eq!(text(&Status::Searching, (0, 0)), "Searching…");
        assert_eq!(
            text(&Status::Searching, (5, 2)),
            "Searching… 5 results in 2 files"
        );
        assert_eq!(text(&done(0, 0, false), (0, 0)), "No results");
        assert_eq!(text(&done(1, 1, false), (1, 1)), "1 result in 1 file");
        assert_eq!(text(&done(7, 3, false), (7, 3)), "7 results in 3 files");
        assert_eq!(
            text(&done(10_000, 40, true), (10_000, 40)),
            "Stopped at 10000 results"
        );
        let (message, is_error) = status_text(&Status::Error("unclosed group".into()), (0, 0));
        assert_eq!((message.as_ref(), is_error), ("unclosed group", true));
        assert!(!status_text(&Status::NoRoot, (0, 0)).1);
    }

    #[test]
    fn long_queries_are_shortened_for_messages() {
        assert_eq!(single_line_label("fn render"), "fn render");
        assert_eq!(single_line_label("a\nb"), "a");
        let long = "x".repeat(80);
        let short = single_line_label(&long);
        assert_eq!(short.chars().count(), 60);
        assert!(short.ends_with('…'));
    }

    #[test]
    fn paths_split_into_name_and_directory() {
        assert_eq!(
            split_path(Path::new("crates/app/src/main.rs")),
            ("main.rs".into(), "crates/app/src".into())
        );
        assert_eq!(
            split_path(Path::new("Cargo.toml")),
            ("Cargo.toml".into(), String::new())
        );
    }

    #[test]
    fn a_named_file_splits_into_name_and_directory_with_their_matches() {
        // README.md under docs/: «radme» in the name, a `d` in the directory (a path query).
        let (name, name_positions, dir, dir_positions) =
            split_named("docs/README.md", &[0, 5, 7, 8, 9]);
        assert_eq!((name.as_str(), dir.as_str()), ("README.md", "docs"));
        assert_eq!(name_positions, [0, 2, 3, 4]);
        assert_eq!(dir_positions, [0]);
        // A file in the root has no directory; Cyrillic positions are characters.
        let (name, name_positions, dir, _) = split_named("план.md", &[0, 1]);
        assert_eq!((name.as_str(), dir.as_str()), ("план.md", ""));
        assert_eq!(name_positions, [0, 1]);
    }
}
