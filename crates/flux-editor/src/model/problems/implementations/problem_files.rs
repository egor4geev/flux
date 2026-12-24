use std::path::Path;
use std::sync::Arc;

use crate::model::diagnostics::{Problem, Severity};
use crate::model::problems::{ProblemFiles, ProblemRow, ProblemScope};

/// A line and a column, both 1-based.
type Place = (usize, usize);

fn place(problem: &Problem) -> Place {
    (problem.line, problem.column)
}

impl ProblemFiles {
    /// The problems of a file as they are now, hints left out. `false` — the same as before.
    pub fn set(&mut self, path: &Path, mut problems: Vec<Problem>) -> bool {
        problems.retain(|problem| problem.severity != Severity::Hint);
        problems.sort_by_key(|problem| (place(problem), problem.severity));
        if problems.is_empty() {
            return self.files.remove(path).is_some();
        }
        match self.files.get_mut(path) {
            Some(known) if *known == problems => false,
            Some(known) => {
                *known = problems;
                true
            }
            None => {
                self.files.insert(Arc::from(path), problems);
                true
            }
        }
    }

    pub fn clear(&mut self) {
        self.files.clear();
    }

    /// The problems of a file.
    pub fn of(&self, path: &Path) -> &[Problem] {
        self.files.get(path).map_or(&[], Vec::as_slice)
    }

    /// Errors and warnings of the project, for the status bar.
    pub fn counts(&self) -> (usize, usize) {
        let count = |severity| {
            self.files
                .values()
                .flatten()
                .filter(|problem| problem.severity == severity)
                .count()
        };
        (count(Severity::Error), count(Severity::Warning))
    }

    /// How many problems `scope` has; `active` is the file of the active tab.
    pub fn count(&self, scope: ProblemScope, active: Option<&Path>) -> usize {
        match scope {
            ProblemScope::Project => self.files.values().map(Vec::len).sum(),
            ProblemScope::File => active.map_or(0, |path| self.of(path).len()),
        }
    }

    /// The files of `scope` in the list's order: those with errors, then the others, by path.
    fn listed(&self, scope: ProblemScope, active: Option<&Path>) -> Vec<(&Arc<Path>, &[Problem])> {
        let mut files: Vec<(&Arc<Path>, &[Problem])> = self
            .files
            .iter()
            .filter(|(path, _)| scope == ProblemScope::Project || active == Some(path.as_ref()))
            .map(|(path, problems)| (path, problems.as_slice()))
            .collect();
        files.sort_by_key(|(_, problems)| {
            !problems
                .iter()
                .any(|problem| problem.severity == Severity::Error)
        });
        files
    }

    /// The rows of the list: a heading per file, its problems under it.
    pub fn rows(&self, scope: ProblemScope, active: Option<&Path>) -> Vec<ProblemRow> {
        let mut rows = Vec::new();
        for (path, problems) in self.listed(scope, active) {
            rows.push(ProblemRow::File(path.clone()));
            rows.extend((0..problems.len()).map(|at| ProblemRow::Problem(path.clone(), at)));
        }
        rows
    }

    /// Where the arrows go from the caret in the active file: to the next (or the previous) problem
    /// of the file, past its last one — to the file after it in the list, round the end. Of several
    /// problems at one place, the first.
    pub fn next(
        &self,
        scope: ProblemScope,
        active: Option<&Path>,
        caret: Place,
        forward: bool,
    ) -> Option<(Arc<Path>, usize)> {
        let files = self.listed(scope, active);
        let last = files.len().checked_sub(1)?;
        let first_at = |problems: &[Problem], at: Place| {
            problems.iter().position(|problem| place(problem) == at)
        };
        let here = files
            .iter()
            .position(|(path, _)| active == Some(path.as_ref()));
        if let Some(here) = here {
            let (path, problems) = files[here];
            let found = if forward {
                problems.iter().position(|problem| place(problem) > caret)
            } else {
                problems
                    .iter()
                    .rfind(|problem| place(problem) < caret)
                    .and_then(|problem| first_at(problems, place(problem)))
            };
            if let Some(at) = found {
                return Some((path.clone(), at));
            }
        }
        let (path, problems) = files[match (here, forward) {
            (Some(here), true) if here < last => here + 1,
            (_, true) => 0,
            (Some(here), false) if here > 0 => here - 1,
            (_, false) => last,
        }];
        let at = match forward {
            true => 0,
            false => problems
                .last()
                .and_then(|problem| first_at(problems, place(problem)))?,
        };
        Some((path.clone(), at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem(line: usize, column: usize, severity: Severity) -> Problem {
        Problem {
            line,
            column,
            severity,
            message: format!("{line}:{column}"),
            origin: None,
        }
    }

    fn warning(line: usize) -> Problem {
        problem(line, 1, Severity::Warning)
    }

    fn error(line: usize) -> Problem {
        problem(line, 1, Severity::Error)
    }

    /// `a.rs` with two warnings, `b.rs` with an error between warnings, `c.rs` with a note.
    fn project() -> ProblemFiles {
        let mut files = ProblemFiles::default();
        assert!(files.set(Path::new("/p/a.rs"), vec![warning(9), warning(2)]));
        assert!(files.set(
            Path::new("/p/b.rs"),
            vec![warning(1), error(5), warning(5), warning(7)]
        ));
        assert!(files.set(Path::new("/p/c.rs"), vec![problem(3, 4, Severity::Info)]));
        files
    }

    fn text(rows: &[ProblemRow]) -> Vec<String> {
        rows.iter()
            .map(|row| match row {
                ProblemRow::File(path) => path.display().to_string(),
                ProblemRow::Problem(_, at) => at.to_string(),
            })
            .collect()
    }

    #[test]
    fn files_with_errors_come_first_and_problems_follow_the_text() {
        let files = project();
        assert_eq!(
            text(&files.rows(ProblemScope::Project, None)),
            [
                "/p/b.rs", "0", "1", "2", "3", "/p/a.rs", "0", "1", "/p/c.rs", "0"
            ]
        );
        assert_eq!(files.of(Path::new("/p/a.rs")), [warning(2), warning(9)]);
        // Of two at one place, the error.
        assert_eq!(files.of(Path::new("/p/b.rs"))[1], error(5));
        assert_eq!(files.counts(), (1, 5));
    }

    #[test]
    fn this_file_lists_only_the_active_one() {
        let files = project();
        let active = Some(Path::new("/p/a.rs"));
        assert_eq!(
            text(&files.rows(ProblemScope::File, active)),
            ["/p/a.rs", "0", "1"]
        );
        assert_eq!(files.count(ProblemScope::File, active), 2);
        assert_eq!(files.count(ProblemScope::Project, active), 7);
        // No tab, or a file without problems.
        assert!(files.rows(ProblemScope::File, None).is_empty());
        assert_eq!(files.count(ProblemScope::File, None), 0);
        let clean = Some(Path::new("/p/d.rs"));
        assert!(files.rows(ProblemScope::File, clean).is_empty());
    }

    #[test]
    fn a_file_without_problems_leaves_the_list() {
        let mut files = project();
        let path = Path::new("/p/a.rs");
        // The same again is no news, whatever order it came in.
        assert!(!files.set(path, vec![warning(2), warning(9)]));
        // Hints aren't problems.
        assert!(files.set(path, vec![problem(1, 1, Severity::Hint)]));
        assert!(files.of(path).is_empty());
        assert!(!files.set(path, Vec::new()));
        files.clear();
        assert!(files.rows(ProblemScope::Project, None).is_empty());
        assert_eq!(files.counts(), (0, 0));
    }

    #[test]
    fn arrows_go_through_the_file_and_on_to_the_next_one() {
        let files = project();
        let step = |active: &str, caret: Place, forward: bool| {
            files
                .next(
                    ProblemScope::Project,
                    Some(Path::new(active)),
                    caret,
                    forward,
                )
                .map(|(path, at)| (path.display().to_string(), at))
        };
        let to = |path: &str, at: usize| Some((path.to_string(), at));
        // In the file, from the caret; two problems of line 5 are one stop.
        assert_eq!(step("/p/b.rs", (1, 1), true), to("/p/b.rs", 1));
        assert_eq!(step("/p/b.rs", (5, 1), true), to("/p/b.rs", 3));
        assert_eq!(step("/p/b.rs", (7, 1), false), to("/p/b.rs", 1));
        // Past the last one, the next file of the list; round the end.
        assert_eq!(step("/p/b.rs", (7, 1), true), to("/p/a.rs", 0));
        assert_eq!(step("/p/c.rs", (3, 4), true), to("/p/b.rs", 0));
        assert_eq!(step("/p/a.rs", (2, 1), false), to("/p/b.rs", 3));
        assert_eq!(step("/p/b.rs", (1, 1), false), to("/p/c.rs", 0));
        // From a file that isn't in the list: its ends.
        assert_eq!(step("/p/d.rs", (4, 4), true), to("/p/b.rs", 0));
        assert_eq!(step("/p/d.rs", (4, 4), false), to("/p/c.rs", 0));
    }

    #[test]
    fn arrows_stay_in_the_file_when_the_list_is_its_own() {
        let files = project();
        let active = Some(Path::new("/p/a.rs"));
        let step = |caret, forward| {
            files
                .next(ProblemScope::File, active, caret, forward)
                .map(|(_, at)| at)
        };
        assert_eq!(step((2, 1), true), Some(1));
        assert_eq!(step((9, 1), true), Some(0));
        assert_eq!(step((2, 1), false), Some(1));
        let none = ProblemFiles::default();
        assert!(
            none.next(ProblemScope::Project, active, (1, 1), true)
                .is_none()
        );
    }
}
