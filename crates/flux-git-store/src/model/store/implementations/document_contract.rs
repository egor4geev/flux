//! Pure path checks for [`crate::GitDocument`] updates (HEAD moves and stale async base reads).

use std::path::Path;

/// Whether a registered document belongs to the repository whose HEAD moved.
pub(in crate::model::store) fn should_reload_for_work_dir(
    doc_path: Option<&Path>,
    work_dir: &Path,
) -> bool {
    doc_path.is_some_and(|path| path.starts_with(work_dir))
}

/// Whether an asynchronously read HEAD base still matches the document's current path.
pub(in crate::model::store) fn should_apply_base(
    current_path: Option<&Path>,
    requested_path: Option<&Path>,
) -> bool {
    current_path == requested_path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reload_requires_path_inside_work_dir() {
        let repo = Path::new("/repo");
        assert!(should_reload_for_work_dir(
            Some(Path::new("/repo/src/lib.rs")),
            repo
        ));
        assert!(!should_reload_for_work_dir(
            Some(Path::new("/other/src/lib.rs")),
            repo
        ));
        assert!(!should_reload_for_work_dir(None, repo));
    }

    #[test]
    fn renamed_document_rejects_stale_base() {
        let old = Path::new("/repo/old.rs");
        let renamed = Path::new("/repo/new.rs");
        assert!(should_apply_base(Some(old), Some(old)));
        assert!(!should_apply_base(Some(renamed), Some(old)));
        assert!(!should_apply_base(None, Some(old)));
        assert!(should_apply_base(None, None));
    }
}
