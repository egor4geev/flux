use std::path::Path;

use crate::model::fuzzy::{PathInjector, path_string};

impl PathInjector {
    /// Adds a path relative to the project root.
    pub fn push(&self, relative: &Path) {
        let path = path_string(relative);
        self.injector.push(path, |path, columns| {
            columns[0] = path.as_ref().into();
        });
    }
}
