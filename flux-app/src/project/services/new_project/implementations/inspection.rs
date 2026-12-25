use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use crate::project::services::new_project::Destination;

/// What the Finder leaves in a folder it only showed.
const FINDER_FILE: &str = ".DS_Store";

/// What stands at `parent/name` now. It may change until the project is written, which looks again.
pub(crate) fn inspect(parent: &Path, name: &str) -> Destination {
    match fs::metadata(parent) {
        Ok(parent) if parent.is_dir() => {}
        Err(error) if is_denied(&error) => return Destination::Denied,
        _ => return Destination::NoParent,
    }
    let root = parent.join(name);
    match fs::symlink_metadata(&root) {
        Ok(found) if found.is_dir() => match is_empty(&root) {
            Ok(true) => Destination::Empty,
            Ok(false) => Destination::Occupied,
            Err(_) => Destination::Denied,
        },
        Ok(_) => Destination::NotAFolder,
        Err(error) if is_denied(&error) => Destination::Denied,
        Err(_) => Destination::Free,
    }
}

fn is_empty(folder: &Path) -> io::Result<bool> {
    for entry in fs::read_dir(folder)? {
        if entry?.file_name() != FINDER_FILE {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) fn is_denied(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem
    )
}
