use nucleo::pattern::{CaseMatching, Normalization, Pattern};
use nucleo::{Config, Matcher, Utf32Str};

use crate::model::fuzzy::{Haystack, NameMatch, char_positions};

/// The shortest query [`match_file_names`] looks for names with: one or two letters are in half of
/// the project's names.
pub const MIN_NAME_QUERY: usize = 3;

/// The query can be a file's name or path: [`MIN_NAME_QUERY`] characters or more, letters, digits
/// and `. _ - / + @ ~ #` only. Spaces and the characters of code (`(`, `=`, `;`, quotes) mean text;
/// so do the special characters of the fuzzy syntax (`!`, `^`, `$`, `'`).
pub fn is_name_query(query: &str) -> bool {
    query.chars().count() >= MIN_NAME_QUERY
        && query.chars().all(|c| {
            c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '/' | '+' | '@' | '~' | '#')
        })
}

/// The files whose names look like `query` (relative paths with `/`), as Find in Files lists them
/// above the text it found: a name typed there — even with a typo («radme.md») — gives the file.
///
/// Only a name query counts ([`is_name_query`]). It is matched as ⌘P matches (nucleo, the score of
/// paths, smart case), but against the file's name — against the whole path only when the query
/// has a `/`, so `test` doesn't bring every file under `tests/`. And only close matches stay: their
/// score per character of the query is that of consecutive characters and word starts, not of
/// letters scattered over a long name (the shorter the query, the closer: [`min_name_score`]). The
/// result is sorted by score, then shallower, shorter and alphabetically first paths first; the
/// first `limit` of them, with the number of all the matches.
pub fn match_file_names<S: AsRef<str>>(
    query: &str,
    paths: &[S],
    limit: usize,
) -> (Vec<NameMatch>, usize) {
    if !is_name_query(query) {
        return (Vec::new(), 0);
    }
    let whole_path = query.contains('/');
    let haystack = |path: &str| -> usize {
        // The byte where the matched part starts: the name, or the whole path.
        if whole_path {
            0
        } else {
            path.rfind('/').map_or(0, |slash| slash + 1)
        }
    };
    let pattern = Pattern::parse(query, CaseMatching::Smart, Normalization::Smart);
    let mut matcher = Matcher::new(Config::DEFAULT.match_paths());
    let min = min_name_score(query.chars().count());
    let mut buf = Vec::new();
    let mut found: Vec<(usize, u32)> = paths
        .iter()
        .enumerate()
        .filter_map(|(index, path)| {
            let path = path.as_ref();
            let part = &path[haystack(path)..];
            let score = pattern.score(Utf32Str::new(part, &mut buf), &mut matcher)?;
            (score >= min).then_some((index, score))
        })
        .collect();
    let total = found.len();
    let path = |index: usize| paths[index].as_ref();
    found.sort_by(|&(a, score_a), &(b, score_b)| {
        let (a, b) = (path(a), path(b));
        score_b
            .cmp(&score_a)
            .then_with(|| a.matches('/').count().cmp(&b.matches('/').count()))
            .then_with(|| a.len().cmp(&b.len()))
            .then_with(|| a.cmp(b))
    });
    found.truncate(limit);
    let mut indices = Vec::new();
    let matches = found
        .into_iter()
        .map(|(index, score)| {
            let path = path(index);
            let start = haystack(path);
            let part = &path[start..];
            indices.clear();
            pattern.indices(Utf32Str::new(part, &mut buf), &mut matcher, &mut indices);
            let offset = path[..start].chars().count();
            let positions = char_positions(part, &mut indices, Haystack::Str)
                .into_iter()
                .map(|position| position + offset)
                .collect();
            NameMatch {
                index,
                score,
                positions,
            }
        })
        .collect();
    (matches, total)
}

/// The least score of a close match for a query of `chars` characters: per character, a match
/// (16) plus the bonuses of consecutive characters and word starts minus the gaps. Calibrated on
/// the Flux repository: «radme.md» → `README.md` scores 22.4 per character, «prjsrch» →
/// `project_search.rs` 20.3, while scattered letters stay under 20 («editor.rs» →
/// `claude_history.rs`: 16.6; «let» → `file_tree.rs`: 19); a short query has to be closer still
/// («let» → `arrow-left.svg`: 23).
pub fn min_name_score(chars: usize) -> u32 {
    let per_char = match chars {
        0..=3 => 24,
        4 => 22,
        _ => 20,
    };
    per_char * chars as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(query: &str, paths: &[&str]) -> Vec<String> {
        match_file_names(query, paths, usize::MAX)
            .0
            .into_iter()
            .map(|m| paths[m.index].to_string())
            .collect()
    }

    #[test]
    fn only_queries_that_can_be_names_look_for_files() {
        for query in [
            "radme.md",
            "Cargo.toml",
            "src/ui",
            "flux-app",
            "c++",
            "@scope",
            "план.md",
        ] {
            assert!(is_name_query(query), "{query}");
        }
        let texts = [
            "fn render",
            "Ok(",
            "a = b",
            "x;",
            "'exact",
            "!skip",
            "^start",
            "end$",
            "ab",
        ];
        for query in texts {
            assert!(!is_name_query(query), "{query}");
        }
    }

    #[test]
    fn a_name_with_a_typo_finds_its_file_first_in_the_root() {
        let paths = [
            "crates/flux-syntax/tests/fixtures/README.md",
            "docs/readme-old.txt",
            "README.md",
            "vendor/gpui/README.md",
            "crates/flux-app/src/editor.rs",
        ];
        let (found, total) = match_file_names("radme.md", &paths, 2);
        assert_eq!(total, 3);
        assert_eq!(
            found.iter().map(|m| paths[m.index]).collect::<Vec<_>>(),
            ["README.md", "vendor/gpui/README.md"]
        );
        // README.md: R, then A D M E . m d.
        assert_eq!(found[0].positions, [0, 2, 3, 4, 5, 6, 7, 8]);
        // The positions are in the whole path: the name starts after `vendor/gpui/`.
        assert_eq!(found[1].positions[0], "vendor/gpui/".len());
    }

    #[test]
    fn names_not_directories_unless_the_query_has_a_slash() {
        let paths = [
            "crates/flux-term/tests/pty.rs",
            "crates/flux-term/tests/bench.rs",
            "vendor/gpui/src/test.rs",
            "crates/flux-app/src/ui.rs",
        ];
        assert_eq!(names("test", &paths), ["vendor/gpui/src/test.rs"]);
        assert_eq!(
            names("tests/pty", &paths),
            ["crates/flux-term/tests/pty.rs"]
        );
        let (found, _) = match_file_names("src/ui", &paths, 1);
        assert_eq!(paths[found[0].index], "crates/flux-app/src/ui.rs");
        // A path query's positions start in the directories.
        assert_eq!(found[0].positions[0], "crates/flux-app/".len());
    }

    #[test]
    fn scattered_letters_are_not_a_name() {
        let paths = [
            "crates/flux-app/src/claude_history.rs",
            "crates/flux-app/src/editor.rs",
            "crates/flux-app/src/file_tree.rs",
            "crates/flux-app/assets/icons/arrow-left.svg",
            "crates/flux-app/src/project_search.rs",
        ];
        assert_eq!(
            names("editor.rs", &paths),
            ["crates/flux-app/src/editor.rs"]
        );
        assert!(names("let", &paths).is_empty());
        assert_eq!(
            names("prjsrch", &paths),
            ["crates/flux-app/src/project_search.rs"]
        );
        // Smart case, as in ⌘P: an uppercase letter wants that case.
        assert!(names("Editor", &paths).is_empty());
        // Cyrillic names: the positions are characters.
        let paths = ["заметки/план.md"];
        let (found, _) = match_file_names("план", &paths, 1);
        assert_eq!(found[0].positions, [8, 9, 10, 11]);
    }
}
