use std::path::Path;

use crate::git::model::store::GitRepo;

impl GitRepo {
    /// Whether a path of the working tree is ignored, or inside an ignored directory.
    pub(in crate::git::model::store) fn is_ignored(&self, path: &Path) -> bool {
        path.ancestors()
            .take_while(|dir| *dir != self.repo.work_dir && dir.starts_with(&self.repo.work_dir))
            .any(|dir| self.ignored.contains(dir))
    }
}
