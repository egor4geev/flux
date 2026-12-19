use crate::agents::model::cards::PreviewKind;
use crate::i18n::trf;

/// The first changed block of an edit as removed and added lines (with their 1-based numbers),
/// cut at `max` lines with a "more" line.
pub(in crate::agents) fn preview_lines(
    original: &str,
    proposed: &str,
    max: usize,
) -> Vec<(PreviewKind, Option<u32>, String)> {
    let normalize = |text: &str| text.replace("\r\n", "\n");
    let (original, proposed) = (normalize(original), normalize(proposed));
    let hunks = flux_git::diff_lines(&original, &proposed);
    let Some(hunk) = hunks.first() else {
        return Vec::new();
    };
    let old: Vec<&str> = original.lines().collect();
    let new: Vec<&str> = proposed.lines().collect();
    let mut lines = Vec::new();
    for line in hunk.old.clone() {
        lines.push((
            PreviewKind::Removed,
            Some(line + 1),
            old.get(line as usize).copied().unwrap_or("").to_string(),
        ));
    }
    for line in hunk.new.clone() {
        lines.push((
            PreviewKind::Added,
            Some(line + 1),
            new.get(line as usize).copied().unwrap_or("").to_string(),
        ));
    }
    let rest: usize = hunks
        .iter()
        .skip(1)
        .map(|hunk| hunk.old.len() + hunk.new.len())
        .sum();
    let hidden = lines.len().saturating_sub(max) + rest;
    lines.truncate(max);
    if hidden > 0 {
        lines.push((
            PreviewKind::More,
            None,
            trf("… {0} more changed lines", &[&hidden]),
        ));
    }
    lines
}

/// Lines added and removed by an edit.
pub(in crate::agents) fn line_counts(original: &str, proposed: &str) -> (usize, usize) {
    let normalize = |text: &str| text.replace("\r\n", "\n");
    flux_git::diff_lines(&normalize(original), &normalize(proposed))
        .iter()
        .fold((0, 0), |(added, removed), hunk| {
            (added + hunk.new.len(), removed + hunk.old.len())
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn the_preview_shows_the_first_block() {
        let lines = preview_lines("a\nb\nc\n", "a\nB\nc\n", 6);
        assert_eq!(
            lines,
            vec![
                (PreviewKind::Removed, Some(2), "b".to_string()),
                (PreviewKind::Added, Some(2), "B".to_string()),
            ]
        );
        assert_eq!(line_counts("a\nb\n", "a\nB\nC\n"), (2, 1));
        let long: String = (0..20).map(|n| format!("{n}\n")).collect();
        let lines = preview_lines("", &long, 6);
        assert_eq!(lines.len(), 7);
        assert_eq!(lines[6].0, PreviewKind::More);
        let _ = PathBuf::new();
    }
}
