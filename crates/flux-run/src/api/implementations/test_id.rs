use super::super::structs::test_id::TestId;

impl TestId {
    pub fn new<S: Into<String>>(
        scope: impl Into<String>,
        path: impl IntoIterator<Item = S>,
    ) -> Self {
        Self {
            scope: scope.into(),
            path: path.into_iter().map(Into::into).collect(),
        }
    }

    /// The last name on the way to it: the test's own; of a whole scope, the scope's.
    pub fn name(&self) -> &str {
        self.path.last().unwrap_or(&self.scope)
    }

    /// The group it is in; none for a whole scope.
    pub fn parent(&self) -> Option<Self> {
        let (_, path) = self.path.split_last()?;
        Some(Self::new(self.scope.clone(), path.iter().cloned()))
    }

    /// `other` is this test, one of its cases, or a test of this group.
    pub fn contains(&self, other: &Self) -> bool {
        self.scope == other.scope && other.path.starts_with(&self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_contains_its_tests_and_a_test_its_cases() {
        let group = TestId::new("src/lib.rs", ["parser", "tests"]);
        let test = TestId::new("src/lib.rs", ["parser", "tests", "reads"]);
        assert!(group.contains(&test));
        assert!(test.contains(&test));
        assert!(!test.contains(&group));
        assert!(!TestId::new("src/main.rs", ["parser"]).contains(&test));
        assert!(!TestId::new("src/lib.rs", ["parse"]).contains(&test));
        assert_eq!(test.parent().unwrap(), group);
        assert_eq!(test.name(), "reads");
        let scope = TestId::new("src/lib.rs", [""; 0]);
        assert!(scope.contains(&test));
        assert_eq!((scope.name(), scope.parent()), ("src/lib.rs", None));
    }
}
