//! Going through the list of tests with the keys. Line 0 is the whole run, the rows follow it.

use flux_run::{TestId, TestRow};

use crate::run::ui::panel::ListSpot;

impl ListSpot {
    /// What stands at line `line`.
    pub(in crate::run::ui::panel) fn at(rows: &[TestRow], line: usize) -> Option<Self> {
        let Some(index) = line.checked_sub(1) else {
            return Some(Self::All);
        };
        let row = rows.get(index)?;
        Some(match row.group {
            Some(_) => Self::Group(row.id.clone()),
            None => Self::Test(row.id.clone()),
        })
    }

    pub(in crate::run::ui::panel) fn of(test: Option<&TestId>) -> Self {
        test.map_or(Self::All, |test| Self::Test(test.clone()))
    }

    /// Its line; none while a filter, the search or a closed group hides it.
    pub(in crate::run::ui::panel) fn line(&self, rows: &[TestRow]) -> Option<usize> {
        let place = |id: &TestId, group: bool| {
            rows.iter()
                .position(|row| row.group.is_some() == group && row.id == *id)
                .map(|index| index + 1)
        };
        match self {
            Self::All => Some(0),
            Self::Group(id) => place(id, true),
            Self::Test(id) => place(id, false),
        }
    }

    /// The line above or below. From one that is hidden, the keys begin with the first row.
    pub(in crate::run::ui::panel) fn step(&self, rows: &[TestRow], down: bool) -> Self {
        let line = match (self.line(rows), down) {
            (Some(line), true) => (line + 1).min(rows.len()),
            (Some(line), false) => line.saturating_sub(1),
            (None, true) => 1.min(rows.len()),
            (None, false) => 0,
        };
        Self::at(rows, line).unwrap_or_default()
    }

    /// The group a test stands in, for the way out of it.
    pub(in crate::run::ui::panel) fn group(&self, rows: &[TestRow]) -> Option<Self> {
        let line = self.line(rows)?;
        let group = rows[..line].iter().rev().find(|row| row.group.is_some())?;
        Some(Self::Group(group.id.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(path: &[&str], group: Option<usize>) -> TestRow {
        let id = TestId::new("src/lib.rs", path.iter().copied());
        TestRow {
            label: id.name().to_string(),
            id,
            group,
            status: None,
            time: None,
        }
    }

    fn test(path: &[&str]) -> ListSpot {
        ListSpot::Test(row(path, None).id)
    }

    fn group(path: &[&str]) -> ListSpot {
        ListSpot::Group(row(path, None).id)
    }

    #[test]
    fn the_keys_go_from_the_whole_run_to_the_last_test_and_stop_there() {
        let rows = [
            row(&["parser"], Some(2)),
            row(&["parser", "reads"], None),
            row(&["parser", "fails"], None),
        ];
        let mut spot = ListSpot::All;
        assert_eq!(spot.step(&rows, false), ListSpot::All);
        for expected in [
            group(&["parser"]),
            test(&["parser", "reads"]),
            test(&["parser", "fails"]),
            test(&["parser", "fails"]),
        ] {
            spot = spot.step(&rows, true);
            assert_eq!(spot, expected);
        }
        assert_eq!(spot.group(&rows), Some(group(&["parser"])));
        assert_eq!(ListSpot::All.step(&[], true), ListSpot::All);
    }

    #[test]
    fn a_test_the_filter_hides_stays_chosen_and_the_keys_begin_from_the_top() {
        let rows = [row(&["parser"], Some(1)), row(&["parser", "fails"], None)];
        let hidden = test(&["parser", "reads"]);
        assert_eq!(hidden.line(&rows), None);
        assert_eq!(hidden.step(&rows, true), group(&["parser"]));
        assert_eq!(hidden.step(&rows, false), ListSpot::All);
    }

    #[test]
    fn a_test_with_cases_is_not_its_group() {
        let rows = [
            row(&[], Some(1)),
            row(&["TestSum"], None),
            row(&["TestSum"], Some(1)),
            row(&["TestSum", "one"], None),
        ];
        assert_eq!(test(&["TestSum"]).line(&rows), Some(2));
        assert_eq!(group(&["TestSum"]).line(&rows), Some(3));
        assert_eq!(
            test(&["TestSum", "one"]).group(&rows),
            Some(group(&["TestSum"]))
        );
    }
}
