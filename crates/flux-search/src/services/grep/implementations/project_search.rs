use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use grep_matcher::LineTerminator;
use grep_regex::RegexMatcher;
use grep_searcher::{BinaryDetection, Searcher, SearcherBuilder};
use ignore::WalkState;

use crate::files::{file_entry, relative, walker};
use crate::services::grep::{
    Collector, Counters, FileMatches, FoundLine, GrepOptions, GrepSummary,
};
use crate::{QueryError, SearchQuery};

/// Searches the project files for the query, using the same walk rules as
/// [`walk_files`](crate::files::walk_files). Binary files (containing a NUL byte) and files larger
/// than [`GrepOptions::max_file_bytes`] are skipped. Blocks until the search finishes, so call it
/// in the background. `sink` is called from worker threads, once per file, in arbitrary order. An
/// error in the query is returned immediately, before the walk; an empty query searches for
/// nothing.
pub fn search_project(
    root: &Path,
    query: &SearchQuery,
    options: &GrepOptions,
    cancel: &AtomicBool,
    sink: impl Fn(FileMatches) + Sync,
) -> Result<GrepSummary, QueryError> {
    if query.is_empty() {
        return Ok(GrepSummary::default());
    }
    let matcher = query.line_matcher()?;
    let counters = Counters::default();
    walker(root, Some(options.max_file_bytes))
        .build_parallel()
        .run(|| {
            let mut searcher = SearcherBuilder::new()
                .line_terminator(LineTerminator::crlf())
                .binary_detection(BinaryDetection::quit(b'\0'))
                .line_number(true)
                .build();
            let (matcher, counters, sink) = (&matcher, &counters, &sink);
            Box::new(move |entry| {
                if cancel.load(Ordering::Relaxed) {
                    counters.cancelled.store(true, Ordering::Relaxed);
                    return WalkState::Quit;
                }
                if counters.truncated.load(Ordering::Relaxed) {
                    return WalkState::Quit;
                }
                let Some(entry) = file_entry(entry) else {
                    return WalkState::Continue;
                };
                let path = relative(root, entry.path());
                if options.files.as_ref().is_some_and(|mask| !mask.fits(path)) {
                    return WalkState::Continue;
                }
                let lines = search_file(&mut searcher, matcher, entry.path(), options, cancel);
                counters.files_searched.fetch_add(1, Ordering::Relaxed);
                let Some(lines) = counters.take(lines, options.max_matches) else {
                    return WalkState::Continue;
                };
                counters.files_matched.fetch_add(1, Ordering::Relaxed);
                sink(FileMatches {
                    path: path.to_path_buf(),
                    lines,
                });
                if counters.truncated.load(Ordering::Relaxed) {
                    WalkState::Quit
                } else {
                    WalkState::Continue
                }
            })
        });
    Ok(counters.summary(options.max_matches))
}

/// Matches in a single file; empty for a binary or unreadable file.
fn search_file(
    searcher: &mut Searcher,
    matcher: &RegexMatcher,
    path: &Path,
    options: &GrepOptions,
    cancel: &AtomicBool,
) -> Vec<FoundLine> {
    let mut collector = Collector {
        matcher,
        max_line_chars: options.max_line_chars,
        cancel,
        lines: Vec::new(),
        binary: false,
    };
    let searched = searcher.search_path(matcher, path, &mut collector);
    if searched.is_err() || collector.binary {
        return Vec::new();
    }
    collector.lines
}

#[cfg(test)]
// The ranges in the expectations are specifically lists of ranges, not `(a..b).collect()`.
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;
    use crate::files::tests::tree;
    use crate::services::grep::LineMatch;
    use std::fs;
    use std::ops::Range;
    use std::sync::Mutex;

    fn search(
        root: &Path,
        query: &SearchQuery,
        options: &GrepOptions,
    ) -> (Vec<FileMatches>, GrepSummary) {
        let found = Mutex::new(Vec::new());
        let summary = search_project(root, query, options, &AtomicBool::new(false), |file| {
            found.lock().unwrap().push(file)
        })
        .unwrap();
        let mut found = found.into_inner().unwrap();
        found.sort_by(|a, b| a.path.cmp(&b.path));
        (found, summary)
    }

    fn line(line: usize, text: &str, ranges: &[Range<usize>]) -> LineMatch {
        LineMatch {
            line,
            text: text.into(),
            column_offset: 0,
            ranges: ranges.to_vec(),
        }
    }

    #[test]
    fn finds_lines_with_char_columns() {
        let dir = tree(&[
            (".git/HEAD", ""),
            (".gitignore", "ignored/\n"),
            ("a.rs", "fn main() {\n    let привет = \"мир\"; // мир\n}\n"),
            ("b.txt", "no match here\r\nМИР 👍🏽 мир\r\n"),
            ("ignored/c.txt", "мир"),
        ]);
        let (files, summary) = search(
            dir.path(),
            &SearchQuery::new("мир"),
            &GrepOptions::default(),
        );
        assert_eq!(
            files,
            [
                FileMatches {
                    path: "a.rs".into(),
                    lines: vec![line(
                        1,
                        "    let привет = \"мир\"; // мир",
                        &[18..21, 27..30]
                    )],
                },
                FileMatches {
                    path: "b.txt".into(),
                    lines: vec![line(1, "МИР 👍🏽 мир", &[0..3, 7..10])],
                },
            ]
        );
        assert_eq!(summary.files_matched, 2);
        assert_eq!(summary.matches, 4);
        assert_eq!(summary.files_searched, 3, "a.rs, b.txt, .gitignore");
        assert!(!summary.truncated && !summary.cancelled);
    }

    #[test]
    fn regex_word_and_anchors_work_per_line() {
        let dir = tree(&[("x.txt", "foo food\r\nbar foo\r\n")]);
        let word = SearchQuery {
            whole_word: true,
            ..SearchQuery::new("foo")
        };
        let (files, _) = search(dir.path(), &word, &GrepOptions::default());
        let lines: Vec<_> = files[0]
            .lines
            .iter()
            .map(|l| (l.line, l.ranges.clone()))
            .collect();
        assert_eq!(lines, [(0, vec![0..3]), (1, vec![4..7])]);

        let at_end = SearchQuery {
            regex: true,
            ..SearchQuery::new("foo$")
        };
        let (files, _) = search(dir.path(), &at_end, &GrepOptions::default());
        assert_eq!(files[0].lines, [line(1, "bar foo", &[4..7])]);
    }

    #[test]
    fn bad_regex_fails_before_walking() {
        let dir = tree(&[("x.txt", "x")]);
        let query = SearchQuery {
            regex: true,
            ..SearchQuery::new("(x")
        };
        let result = search_project(
            dir.path(),
            &query,
            &GrepOptions::default(),
            &AtomicBool::new(false),
            |_| panic!("no results expected"),
        );
        assert_eq!(
            result.unwrap_err().message,
            "regex parse error: unclosed group"
        );
    }

    #[test]
    fn binary_and_large_files_are_skipped() {
        let dir = tree(&[("text.txt", "needle\n"), ("small.txt", "needle")]);
        let mut binary = b"needle\n".to_vec();
        binary.extend(std::iter::repeat_n(0u8, 10));
        binary.extend(b"needle\n");
        fs::write(dir.path().join("bin.dat"), binary).unwrap();
        fs::write(dir.path().join("big.txt"), "needle\n".repeat(1000)).unwrap();
        let options = GrepOptions {
            max_file_bytes: 1000,
            ..GrepOptions::default()
        };
        let (files, _) = search(dir.path(), &SearchQuery::new("needle"), &options);
        let paths: Vec<_> = files.iter().map(|f| f.path.to_str().unwrap()).collect();
        assert_eq!(paths, ["small.txt", "text.txt"]);
    }

    #[test]
    fn long_lines_are_windowed_around_the_first_match() {
        let long = format!(
            "{}needle{}needle{}",
            "ы".repeat(1000),
            "x".repeat(50),
            "z".repeat(500)
        );
        let dir = tree(&[("min.js", &long)]);
        let options = GrepOptions {
            max_line_chars: 100,
            ..GrepOptions::default()
        };
        let (files, summary) = search(dir.path(), &SearchQuery::new("needle"), &options);
        let found = &files[0].lines[0];
        assert_eq!(found.column_offset, 1000 - 20);
        assert_eq!(found.text.chars().count(), 100);
        assert_eq!(found.ranges, [20..26, 76..82]);
        assert_eq!(
            &found.text[found.text.char_indices().nth(20).unwrap().0..][..6],
            "needle"
        );
        assert_eq!(summary.matches, 2);

        // A match right at the end of the line: the window is pushed up against the end.
        let tail = format!("{}needle", "x".repeat(500));
        let dir = tree(&[("tail.js", &tail)]);
        let (files, _) = search(dir.path(), &SearchQuery::new("needle"), &options);
        let found = &files[0].lines[0];
        assert_eq!(found.column_offset, 506 - 100);
        assert_eq!(found.ranges, [94..100]);
    }

    #[test]
    fn match_limit_truncates_and_stops() {
        let files: Vec<(String, String)> = (0..20)
            .map(|i| (format!("f{i}.txt"), "hit hit hit\n".repeat(5)))
            .collect();
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(p, c)| (p.as_str(), c.as_str()))
            .collect();
        let dir = tree(&files);
        let options = GrepOptions {
            max_matches: 40,
            ..GrepOptions::default()
        };
        let (found, summary) = search(dir.path(), &SearchQuery::new("hit"), &options);
        let given: usize = found
            .iter()
            .flat_map(|f| &f.lines)
            .map(|l| l.ranges.len())
            .sum();
        assert_eq!(given, 40);
        assert_eq!(summary.matches, 40);
        assert!(summary.truncated);
        assert!(summary.files_matched < 20);
    }

    #[test]
    fn cancelled_search_reports_nothing() {
        let dir = tree(&[("x.txt", "needle")]);
        let summary = search_project(
            dir.path(),
            &SearchQuery::new("needle"),
            &GrepOptions::default(),
            &AtomicBool::new(true),
            |_| panic!("cancelled search must not report"),
        )
        .unwrap();
        assert!(summary.cancelled);
        assert_eq!(summary.matches, 0);
    }

    #[test]
    fn empty_matches_and_empty_query_find_nothing() {
        let dir = tree(&[("x.txt", "abc\n")]);
        let (files, summary) = search(dir.path(), &SearchQuery::new(""), &GrepOptions::default());
        assert!(files.is_empty());
        assert_eq!(summary, GrepSummary::default());
        let empty = SearchQuery {
            regex: true,
            ..SearchQuery::new("z*")
        };
        let (files, _) = search(dir.path(), &empty, &GrepOptions::default());
        assert!(files.is_empty());
    }

    #[test]
    fn invalid_utf8_is_shown_lossy() {
        let dir = tree(&[]);
        fs::write(dir.path().join("latin1.txt"), b"caf\xe9 needle\n").unwrap();
        let (files, _) = search(
            dir.path(),
            &SearchQuery::new("needle"),
            &GrepOptions::default(),
        );
        assert_eq!(files[0].lines, [line(0, "caf\u{fffd} needle", &[5..11])]);
    }
}
