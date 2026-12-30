use crate::api::TargetKind;
use crate::model::targets::Found;

impl Found {
    pub(in crate::model::targets) fn new(kind: TargetKind, name: &str, line: usize) -> Self {
        Self {
            line,
            end: line,
            kind,
            name: name.to_string(),
            path: Vec::new(),
            ignored: false,
            has_cases: false,
        }
    }

    /// A test or a group of them inside of `outer`.
    pub(in crate::model::targets) fn inside(
        mut self,
        outer: Option<&Self>,
        names: impl IntoIterator<Item = String>,
    ) -> Self {
        self.path = outer.map(|outer| outer.path.clone()).unwrap_or_default();
        self.path.extend(names);
        self
    }

    pub(in crate::model::targets) fn is_test(&self) -> bool {
        matches!(self.kind, TargetKind::Test | TargetKind::Suite)
    }
}
