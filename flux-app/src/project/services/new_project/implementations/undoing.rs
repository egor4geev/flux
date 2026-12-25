use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::project::services::new_project::Unfinished;

/// Takes away what the operation made: the files that still have its text, then the folders with
/// nothing else in them. Returns what stayed of it.
pub(crate) fn undo(unfinished: &Unfinished) -> Vec<PathBuf> {
    let mut left = Vec::new();
    for (path, text) in unfinished.files.iter().rev() {
        if !as_made(path, text) || fs::remove_file(path).is_err() {
            keep(path, &mut left);
        }
    }
    for folder in unfinished.folders.iter().rev() {
        // Only an empty folder goes: a file somebody put there keeps it.
        let real = fs::symlink_metadata(folder).is_ok_and(|found| found.is_dir());
        if !real || fs::remove_dir(folder).is_err() {
            keep(folder, &mut left);
        }
    }
    left
}

/// The file has the text it was given, or the start of it when the disk was full.
fn as_made(path: &Path, text: &str) -> bool {
    let is_file = fs::symlink_metadata(path).is_ok_and(|found| found.is_file());
    is_file && fs::read(path).is_ok_and(|found| text.as_bytes().starts_with(&found))
}

/// What is already gone isn't left.
fn keep(path: &Path, left: &mut Vec<PathBuf>) {
    let gone = fs::symlink_metadata(path).is_err_and(|error| error.kind() == ErrorKind::NotFound);
    if !gone {
        left.push(path.to_path_buf());
    }
}
