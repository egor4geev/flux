use std::path::Path;

use crate::api::FileTargets;
use crate::model::targets::implementations::rust;

/// Whether the file, by its name, is of a kind [`detect_targets`] looks through: the text of the
/// others needn't be read.
pub fn may_have_targets(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "rs")
}

/// What can be run in the file `path` of the project `root`, whose text (maybe not saved yet) is
/// `text`. Reads the manifests around it: not for the UI thread.
pub fn detect_targets(root: &Path, path: &Path, text: &str) -> FileTargets {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("rs") => rust::targets(root, path, text),
        _ => FileTargets::default(),
    }
}
