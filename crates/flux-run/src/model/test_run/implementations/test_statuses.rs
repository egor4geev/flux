use crate::api::{TestCounts, TestId, TestStatus};
use crate::model::test_run::{TestRun, TestStatuses};

impl TestStatuses {
    /// The test is now `status`; none — it isn't known any more.
    pub fn set(&mut self, test: &TestId, status: Option<TestStatus>) {
        let before = match status {
            Some(status) => self.tests.insert(test.clone(), status),
            None => self.tests.remove(test),
        };
        if before == status {
            return;
        }
        let change = |counts: &mut TestCounts| {
            if let Some(before) = before {
                *counts.of(before) -= 1;
            }
            if let Some(status) = status {
                *counts.of(status) += 1;
            }
        };
        change(&mut self.all);
        let mut group = test.parent();
        while let Some(id) = group {
            group = id.parent();
            let counts = self.groups.entry(id).or_default();
            change(counts);
        }
    }

    /// How the test is doing; of a group, what its tests come to. A test whose cases are known
    /// (subtests, parameters) is a group too, and its own result counts with theirs.
    pub fn get(&self, id: &TestId) -> Option<TestStatus> {
        let own = self.tests.get(id).copied();
        let inside = self.groups.get(id).and_then(TestCounts::status);
        match (own, inside) {
            (Some(own), Some(inside)) => {
                let mut both = TestCounts::default();
                *both.of(own) += 1;
                *both.of(inside) += 1;
                both.status()
            }
            (own, inside) => own.or(inside),
        }
    }

    /// `run` is over: the tests it hasn't met of the groups it was asked for, and of the scopes that
    /// ran whole, are there no more (renamed, deleted), and what they came to once says nothing of
    /// the group.
    pub fn forget_gone(&mut self, run: &TestRun) {
        if !run.is_complete() {
            return;
        }
        let gone = |test: &&TestId| {
            let ran = run.whole.contains(&test.scope)
                || run.asked.iter().any(|group| group.contains(test));
            ran && !run.places.contains_key(test)
        };
        let gone: Vec<TestId> = self.tests.keys().filter(gone).cloned().collect();
        for test in gone {
            self.set(&test, None);
        }
    }

    /// The tests of a group.
    pub fn counts(&self, group: &TestId) -> TestCounts {
        self.groups.get(group).copied().unwrap_or_default()
    }

    /// All the tests.
    pub fn all(&self) -> TestCounts {
        self.all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_is_what_its_tests_come_to() {
        let id = |path: &[&str]| TestId::new("src/lib.rs", path.iter().copied());
        let mut statuses = TestStatuses::default();
        statuses.set(&id(&["a", "one"]), Some(TestStatus::Passed));
        statuses.set(&id(&["a", "two"]), Some(TestStatus::Running));
        assert_eq!(statuses.get(&id(&["a"])), Some(TestStatus::Running));
        statuses.set(&id(&["a", "two"]), Some(TestStatus::Failed));
        statuses.set(&id(&["b", "three"]), Some(TestStatus::Skipped));
        assert_eq!(statuses.get(&id(&["a"])), Some(TestStatus::Failed));
        assert_eq!(statuses.get(&id(&["b"])), Some(TestStatus::Skipped));
        assert_eq!(statuses.get(&id(&[])), Some(TestStatus::Failed));
        assert_eq!(statuses.get(&id(&["c"])), None);
        assert_eq!(
            statuses.all(),
            TestCounts {
                passed: 1,
                failed: 1,
                skipped: 1,
                running: 0
            }
        );
        // Run again: the old result doesn't count twice.
        statuses.set(&id(&["a", "two"]), Some(TestStatus::Passed));
        assert_eq!(statuses.get(&id(&["a"])), Some(TestStatus::Passed));
        statuses.set(&id(&["a", "two"]), None);
        statuses.set(&id(&["a", "one"]), None);
        assert_eq!(statuses.get(&id(&["a"])), None);
        // A test with cases.
        statuses.set(&id(&["cases"]), Some(TestStatus::Passed));
        statuses.set(&id(&["cases", "1-2"]), Some(TestStatus::Failed));
        assert_eq!(statuses.get(&id(&["cases"])), Some(TestStatus::Failed));
    }
}
