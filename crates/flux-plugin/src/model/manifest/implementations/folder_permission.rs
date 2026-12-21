use std::path::{Path, PathBuf};

use crate::model::manifest::FolderPermission;

impl FolderPermission {
    /// The folder's absolute path: "~" is the home folder. On Windows in its separators:
    /// "~/.config/gh" is `C:\Users\me\.config\gh`.
    pub fn resolve(&self, home: &Path) -> PathBuf {
        self.resolve_in(home, flux_platform::PathStyle::NATIVE)
    }

    pub(in crate::model::manifest) fn resolve_in(
        &self,
        home: &Path,
        style: flux_platform::PathStyle,
    ) -> PathBuf {
        let separator = |c| style.is_separator(c);
        match self.path.strip_prefix('~') {
            Some(rest) => home.join(style.native(rest.trim_start_matches(separator)).as_ref()),
            None => PathBuf::from(style.native(&self.path).as_ref()),
        }
    }
}
