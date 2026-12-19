use std::fs;
use std::path::{Path, PathBuf};

use crate::repo::Repo;
use crate::services::testing::{Sandbox, commit_all, configure, git, run, url, write};

impl Sandbox {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = flux_platform::path_style::canonicalize(dir.path()).unwrap();
        Self { _dir: dir, root }
    }

    /// A fresh repository at `name` with its first branch `main`.
    pub fn repo(&self, name: &str) -> Repo {
        let path = self.root.join(name);
        fs::create_dir_all(&path).unwrap();
        run(&path, &["init", "-q", "-b", "main"]);
        configure(&path);
        Repo::discover(&path).unwrap()
    }

    /// A bare repository at `name`: a remote.
    pub fn bare(&self, name: &str) -> PathBuf {
        run(&self.root, &["init", "-q", "--bare", "-b", "main", name]);
        self.root.join(name)
    }

    /// A clone of `remote` at `name` (a teammate).
    pub fn clone(&self, remote: &Path, name: &str) -> Repo {
        run(&self.root, &["clone", "-q", &url(remote), name]);
        let path = self.root.join(name);
        configure(&path);
        Repo::discover(&path).unwrap()
    }

    /// A repository with one commit on `main`, pushed to a bare remote `origin` (upstream set), and
    /// the remote's path.
    pub fn with_remote(&self) -> (Repo, PathBuf) {
        let remote = self.bare("remote.git");
        let repo = self.repo("work");
        git(&repo, &["remote", "add", "origin", &url(&remote)]);
        write(&repo, "a.txt", "one\ntwo\nthree\n");
        commit_all(&repo, "First");
        git(&repo, &["push", "-q", "-u", "origin", "main"]);
        (repo, remote)
    }
}
