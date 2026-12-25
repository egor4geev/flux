use std::path::PathBuf;

use flux_git::{Hunk, apply_hunks, diff_lines};

use crate::model::transcript::{LineKind, PatchLine};
use crate::ui::turns::review::{ReviewFile, ReviewHunk};

/// Unchanged lines shown on each side of a change.
const CONTEXT: usize = 3;

impl ReviewFile {
    pub(in crate::ui::turns::review) fn new(
        path: PathBuf,
        before: Option<String>,
        now: Option<String>,
    ) -> Self {
        let (old, new) = (
            before.as_deref().unwrap_or(""),
            now.as_deref().unwrap_or(""),
        );
        let changes = diff_lines(old, new);
        let (old_lines, new_lines): (Vec<&str>, Vec<&str>) =
            (old.lines().collect(), new.lines().collect());
        let hunks: Vec<ReviewHunk> = (0..changes.len())
            .map(|index| ReviewHunk {
                hunk: changes[index].clone(),
                lines: hunk_lines(&changes, index, &old_lines, &new_lines),
            })
            .collect();
        let count = |span: &std::ops::Range<u32>| (span.end - span.start) as usize;
        Self {
            added: changes.iter().map(|hunk| count(&hunk.new)).sum(),
            removed: changes.iter().map(|hunk| count(&hunk.old)).sum(),
            path,
            hunks,
            before,
            now,
        }
    }

    /// The file's text with the change `index` undone; `None` — nothing of a new file is left.
    pub(in crate::ui::turns::review) fn without(&self, index: usize) -> Option<String> {
        let (old, new) = (
            self.before.as_deref().unwrap_or(""),
            self.now.as_deref().unwrap_or(""),
        );
        let hunks: Vec<Hunk> = self.hunks.iter().map(|hunk| hunk.hunk.clone()).collect();
        let undone = hunks.get(index).cloned();
        if self.before.is_none() && hunks.len() <= 1 {
            return None;
        }
        Some(apply_hunks(old, new, &hunks, |hunk| {
            Some(hunk) != undone.as_ref()
        }))
    }
}

/// The lines of the change `index`: what goes, what comes, and the unchanged ones around — not
/// into the neighboring changes.
fn hunk_lines(changes: &[Hunk], index: usize, old: &[&str], new: &[&str]) -> Vec<PatchLine> {
    let hunk = &changes[index];
    let after_previous = match index.checked_sub(1) {
        Some(previous) => changes[previous].new.end as usize,
        None => 0,
    };
    let until_next = changes
        .get(index + 1)
        .map_or(new.len(), |next| (next.new.start as usize).min(new.len()));
    let (start, end) = (hunk.new.start as usize, hunk.new.end as usize);
    let (old_start, old_end) = (hunk.old.start as usize, hunk.old.end as usize);
    let line = |kind, old: Option<usize>, new: Option<usize>, text: &str| PatchLine {
        kind,
        old: old.map(|line| line + 1),
        new: new.map(|line| line + 1),
        text: text.to_string(),
    };
    let above = start.saturating_sub(CONTEXT).max(after_previous)..start.min(new.len());
    let below = end.min(new.len())..(end + CONTEXT).min(until_next);
    let context =
        |place: usize, old: usize| line(LineKind::Context, Some(old), Some(place), new[place]);
    let mut lines = Vec::new();
    lines.extend(above.map(|place| context(place, old_start - (start - place))));
    lines.extend(
        (old_start..old_end.min(old.len()))
            .map(|place| line(LineKind::Removed, Some(place), None, old[place])),
    );
    lines.extend(
        (start..end.min(new.len()))
            .map(|place| line(LineKind::Added, None, Some(place), new[place])),
    );
    lines.extend(below.map(|place| context(place, old_end + (place - end))));
    lines
}

/// The lines of a change in two columns: unchanged ones on both sides, what went next to what came.
pub(in crate::ui::turns::review) fn side_by_side(
    lines: &[PatchLine],
) -> Vec<(Option<&PatchLine>, Option<&PatchLine>)> {
    let mut rows = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        if matches!(lines[index].kind, LineKind::Context | LineKind::Gap) {
            rows.push((Some(&lines[index]), Some(&lines[index])));
            index += 1;
            continue;
        }
        let of = |kind: LineKind, from: usize| {
            lines[from..]
                .iter()
                .take_while(|line| line.kind == kind)
                .count()
        };
        let removed = of(LineKind::Removed, index);
        let added = of(LineKind::Added, index + removed);
        for row in 0..removed.max(added) {
            rows.push((
                (row < removed).then(|| &lines[index + row]),
                (row < added).then(|| &lines[index + removed + row]),
            ));
        }
        index += removed + added;
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEFORE: &str = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\n";

    fn file(now: &str) -> ReviewFile {
        ReviewFile::new("/p/x.rs".into(), Some(BEFORE.into()), Some(now.into()))
    }

    fn shown(hunk: &ReviewHunk) -> Vec<String> {
        let sign = |kind| match kind {
            LineKind::Added => '+',
            LineKind::Removed => '-',
            _ => ' ',
        };
        let lines = hunk.lines.iter();
        lines
            .map(|line| format!("{}{}", sign(line.kind), line.text))
            .collect()
    }

    #[test]
    fn each_change_stands_with_the_lines_around_it() {
        let file = file("a\nB\nB2\nc\nd\ne\nf\ng\nh\nj\n");
        assert_eq!((file.added, file.removed, file.hunks.len()), (2, 2, 2));
        assert_eq!(
            shown(&file.hunks[0]),
            [" a", "-b", "+B", "+B2", " c", " d", " e"]
        );
        assert_eq!(shown(&file.hunks[1]), [" f", " g", " h", "-i", " j"]);
        let last = file.hunks[1].lines.last().unwrap();
        assert_eq!((last.old, last.new), (Some(10), Some(10)));
    }

    #[test]
    fn neighboring_changes_do_not_repeat_each_other() {
        let file = file("A\nb\nC\nd\ne\nf\ng\nh\ni\nj\n");
        assert_eq!(shown(&file.hunks[0]), ["-a", "+A", " b"]);
        assert_eq!(shown(&file.hunks[1]), [" b", "-c", "+C", " d", " e", " f"]);
    }

    #[test]
    fn a_rejected_change_leaves_the_others() {
        let file = file("A\nb\nc\nd\ne\nf\ng\nh\ni\nJ\n");
        assert_eq!(
            file.without(0).as_deref(),
            Some("a\nb\nc\nd\ne\nf\ng\nh\ni\nJ\n")
        );
        assert_eq!(
            file.without(1).as_deref(),
            Some("A\nb\nc\nd\ne\nf\ng\nh\ni\nj\n")
        );
        let created = ReviewFile::new("/p/new.rs".into(), None, Some("x\n".into()));
        assert_eq!((created.added, created.without(0)), (1, None));
    }

    #[test]
    fn two_columns_put_the_new_text_next_to_the_old() {
        let file = file("a\nB\nB2\nc\nd\ne\nf\ng\nh\ni\nj\n");
        let texts: Vec<_> = side_by_side(&file.hunks[0].lines)
            .into_iter()
            .take(4)
            .map(|(old, new)| {
                (
                    old.map_or("", |line| &line.text),
                    new.map_or("", |line| &line.text),
                )
            })
            .collect();
        assert_eq!(texts, [("a", "a"), ("b", "B"), ("", "B2"), ("c", "c")]);
    }
}
