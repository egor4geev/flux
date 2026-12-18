use std::path::Path;
use std::sync::Arc;

/// The path as a string with `/` between components, used for both display and matching.
pub(in crate::model::fuzzy) fn path_string(path: &Path) -> Arc<str> {
    let path = path.to_string_lossy();
    if std::path::MAIN_SEPARATOR == '/' {
        path.into()
    } else {
        path.replace(std::path::MAIN_SEPARATOR, "/").into()
    }
}
