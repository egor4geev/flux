use std::fs;

use crate::repo::Repo;

/// Writes a file of the working tree (directories are made).
pub(crate) fn write(repo: &Repo, path: &str, content: &str) {
    let path = repo.absolute(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

pub(crate) fn read(repo: &Repo, path: &str) -> String {
    fs::read_to_string(repo.absolute(path)).unwrap()
}
