use crate::search::model::project_search::NamedFiles;

/// Files found by name: shown at first, and at most (after «N more files»).
const NAMED_FILES: usize = 5;

pub(in crate::search) const NAMED_FILES_EXPANDED: usize = 100;

impl NamedFiles {
    /// How many hits are shown.
    pub(in crate::search) fn shown(&self) -> usize {
        if self.expanded {
            self.hits.len()
        } else {
            self.hits.len().min(NAMED_FILES)
        }
    }

    /// The hits that «N more files» would show.
    pub(in crate::search) fn more(&self) -> usize {
        self.hits.len() - self.shown()
    }

    pub(in crate::search) fn clear(&mut self) {
        self.hits.clear();
        self.total = 0;
        self.expanded = false;
        self._matching = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::model::project_search::FileHit;

    #[test]
    fn named_files_show_a_few_until_expanded() {
        let hit = |path: &str| FileHit {
            path: path.into(),
            positions: Vec::new(),
        };
        let mut named = NamedFiles {
            hits: (0..8).map(|i| hit(&format!("f{i}.rs"))).collect(),
            total: 8,
            ..NamedFiles::default()
        };
        assert_eq!((named.shown(), named.more()), (NAMED_FILES, 3));
        named.expanded = true;
        assert_eq!((named.shown(), named.more()), (8, 0));
        named.clear();
        assert_eq!((named.shown(), named.more(), named.total), (0, 0, 0));
        assert!(!named.expanded);
    }
}
