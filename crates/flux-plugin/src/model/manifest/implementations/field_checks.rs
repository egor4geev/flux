//! Checks shared by the manifest's sections: relative paths, unique names.

use std::collections::HashSet;

use crate::model::manifest::ManifestError;

/// A path in the plugin's folder: relative, `/`-separated, without `..`.
pub(in crate::model::manifest) fn check_relative(
    what: &str,
    path: &str,
) -> Result<(), ManifestError> {
    let fine = !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && path.split('/').all(|part| !part.is_empty() && part != "..");
    if fine {
        Ok(())
    } else {
        Err(ManifestError(format!(
            "{what}: \"{path}\" — a path in the plugin's folder, like \"themes/dark.toml\""
        )))
    }
}

pub(in crate::model::manifest) fn unique<'a>(
    what: &str,
    ids: impl Iterator<Item = &'a str>,
) -> Result<(), ManifestError> {
    let mut seen = HashSet::new();
    for id in ids {
        if id.is_empty() {
            return Err(ManifestError(format!("a {what} without an id")));
        }
        if !seen.insert(id) {
            return Err(ManifestError(format!("two of {what} \"{id}\"")));
        }
    }
    Ok(())
}
