use std::path::PathBuf;

/// Shallower first: a parent before its child, and the order is total.
pub(in crate::model::tree) fn sort_parents_first(dirs: &mut [PathBuf]) {
    dirs.sort_by(|a, b| {
        let depth = |path: &PathBuf| path.components().count();
        depth(a).cmp(&depth(b)).then_with(|| a.cmp(b))
    });
}
