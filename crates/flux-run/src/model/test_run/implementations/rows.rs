//! The list of tests: the groups in the order their first tests came, each with its tests.

use std::collections::{HashMap, HashSet};

use crate::api::{TestFilter, TestId, TestRow, TestStatus};
use crate::model::test_run::{TestCase, TestRun};

impl TestRun {
    /// The groups and the tests that `filter` and `query` let through. A group in `folded` stands
    /// without its tests. `query` finds a test by its name and by its group's.
    pub fn rows(&self, filter: TestFilter, query: &str, folded: &HashSet<TestId>) -> Vec<TestRow> {
        let query = query.trim().to_lowercase();
        let mut groups: Vec<(TestId, String, Vec<&TestCase>)> = Vec::new();
        let mut known: HashMap<TestId, usize> = HashMap::new();
        for case in &self.cases {
            let status = self.statuses.tests.get(&case.id).copied();
            let shown = match filter {
                TestFilter::All => true,
                TestFilter::Failed => status == Some(TestStatus::Failed),
                TestFilter::Passed => status == Some(TestStatus::Passed),
            };
            if !shown {
                continue;
            }
            let group = case.id.parent().unwrap_or_else(|| case.id.clone());
            let index = *known.entry(group.clone()).or_insert_with(|| {
                let label = self.group_label(&group);
                groups.push((group, label, Vec::new()));
                groups.len() - 1
            });
            let (_, label, tests) = &mut groups[index];
            let found = query.is_empty()
                || case.id.name().to_lowercase().contains(&query)
                || label.to_lowercase().contains(&query);
            if found {
                tests.push(case);
            }
        }
        let mut rows = Vec::new();
        for (id, label, tests) in groups {
            if tests.is_empty() {
                continue;
            }
            let counts = self.statuses.counts(&id);
            let open = !folded.contains(&id);
            rows.push(TestRow {
                label,
                group: Some(tests.len()),
                status: counts.status(),
                time: None,
                id,
            });
            if open {
                rows.extend(tests.into_iter().map(|case| TestRow {
                    id: case.id.clone(),
                    label: case.id.name().to_string(),
                    group: None,
                    status: self.statuses.tests.get(&case.id).copied(),
                    time: case.time,
                }));
            }
        }
        rows
    }

    /// `flux_run::parser`: what people call the scope, and the way from it.
    pub fn group_label(&self, group: &TestId) -> String {
        let scope = self.titles.get(&group.scope).unwrap_or(&group.scope);
        std::iter::once(scope.as_str())
            .chain(group.path.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(self.runner.separator())
    }
}
