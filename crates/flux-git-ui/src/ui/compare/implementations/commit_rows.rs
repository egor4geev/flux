//! The rows of the commit list and moving among them.

use crate::ui::compare::CommitRow;

/// A header and the commits of each side; a side without any says so.
pub(in crate::ui::compare) fn commit_rows(left: usize, right: usize) -> Vec<CommitRow> {
    let side = |is_left: bool, count: usize| {
        let commits = (0..count).map(move |at| CommitRow::Commit(is_left, at));
        let nothing = (count == 0).then_some(CommitRow::Nothing);
        std::iter::once(CommitRow::Header(is_left))
            .chain(commits)
            .chain(nothing)
    };
    side(true, left).chain(side(false, right)).collect()
}

/// The commit `step` commits away from the row `at`, past the headers; the ends stay.
pub(in crate::ui::compare) fn step_commit(
    rows: &[CommitRow],
    at: Option<usize>,
    step: isize,
) -> Option<usize> {
    let commits: Vec<usize> = (0..rows.len())
        .filter(|&row| matches!(rows[row], CommitRow::Commit(..)))
        .collect();
    let last = commits.len().checked_sub(1)?;
    let Some(now) = at.and_then(|at| commits.iter().position(|&row| row == at)) else {
        return commits.first().copied();
    };
    Some(commits[(now as isize + step).clamp(0, last as isize) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_side_has_a_header_and_its_commits_or_a_note() {
        assert_eq!(
            commit_rows(2, 0),
            vec![
                CommitRow::Header(true),
                CommitRow::Commit(true, 0),
                CommitRow::Commit(true, 1),
                CommitRow::Header(false),
                CommitRow::Nothing,
            ]
        );
    }

    #[test]
    fn steps_go_over_the_headers_and_stop_at_the_ends() {
        let rows = commit_rows(1, 2);
        assert_eq!(step_commit(&rows, None, 1), Some(1));
        assert_eq!(step_commit(&rows, Some(1), 1), Some(3));
        assert_eq!(step_commit(&rows, Some(3), -1), Some(1));
        assert_eq!(step_commit(&rows, Some(4), 1), Some(4));
        assert_eq!(step_commit(&rows, Some(1), -5), Some(1));
        assert_eq!(step_commit(&commit_rows(0, 0), None, 1), None);
    }
}
