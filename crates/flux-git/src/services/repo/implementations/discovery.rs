use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::GitError;
use crate::cli::GitCommand;
use crate::services::repo::Repo;

/// How deep under the project root nested repositories are looked for.
const NESTED_DEPTH: usize = 3;

/// Directories never searched for nested repositories: dependencies and build output.
const SKIPPED_DIRS: &[&str] = &["node_modules", "target", ".venv", "venv", "build", "dist"];

/// The repositories of a project root: the one containing the root (if any) and those nested in it
/// down to a few levels (independent repositories in subfolders, submodules), skipping dependency
/// and build directories. Sorted by working tree; no duplicates.
pub fn find_repos(root: &Path) -> Vec<Repo> {
    let mut repos = Vec::new();
    let mut seen = HashSet::new();
    if let Some(repo) = Repo::discover(root) {
        seen.insert(repo.work_dir.clone());
        repos.push(repo);
    }
    let mut pending = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = pending.pop() {
        if depth >= NESTED_DEPTH {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if !kind.is_dir() {
                continue;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name == ".git" || SKIPPED_DIRS.contains(&name.as_ref()) {
                continue;
            }
            let path = entry.path();
            // A `.git` directory or file (a submodule, a linked worktree) marks a working tree.
            if path.join(".git").exists()
                && let Some(repo) = Repo::discover(&path)
                && seen.insert(repo.work_dir.clone())
            {
                repos.push(repo);
            }
            pending.push((path, depth + 1));
        }
    }
    repos.sort_by(|a, b| a.work_dir.cmp(&b.work_dir));
    repos
}

/// Makes `dir` a repository (`git init`); its first branch is called as the user's git says.
pub fn create_repo(dir: &Path) -> Result<(), GitError> {
    GitCommand::new(dir).args(["init", "-q"]).output().map(drop)
}

/// The innermost repository containing `path`.
pub fn repo_for<'a>(repos: &'a [Repo], path: &Path) -> Option<&'a Repo> {
    repos
        .iter()
        .filter(|repo| repo.contains(path))
        .max_by_key(|repo| repo.work_dir.components().count())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::cli::GitCommand;

    /// A fresh repository with an identity, so that commits work anywhere.
    pub(crate) fn init_repo(dir: &Path) -> Repo {
        let git = |args: &[&str]| {
            GitCommand::new(dir).args(args).output().unwrap();
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["config", "user.name", "Flux Test"]);
        git(&["config", "user.email", "test@flux.dev"]);
        git(&["config", "commit.gpgsign", "false"]);
        // Git for Windows checks files out with `\r\n` by default.
        git(&["config", "core.autocrlf", "false"]);
        Repo::discover(dir).unwrap()
    }

    #[test]
    fn a_created_repository_is_found() {
        let dir = tempfile::tempdir().unwrap();
        let root = flux_platform::path_style::canonicalize(dir.path()).unwrap();
        assert!(find_repos(&root).is_empty());
        create_repo(&root).unwrap();
        assert_eq!(find_repos(&root)[0].work_dir, root);
    }

    #[test]
    fn nested_repositories_are_found_under_the_root() {
        let dir = tempfile::tempdir().unwrap();
        let root = flux_platform::path_style::canonicalize(dir.path()).unwrap();
        for name in ["app", "libs/core", "node_modules/pkg"] {
            let path = root.join(name);
            fs::create_dir_all(&path).unwrap();
            init_repo(&path);
        }
        let repos = find_repos(&root);
        let dirs: Vec<_> = repos.iter().map(|repo| repo.work_dir.clone()).collect();
        assert_eq!(dirs, vec![root.join("app"), root.join("libs/core")]);
        let file = root.join("libs/core/src/x.rs");
        assert_eq!(
            repo_for(&repos, &file).map(|repo| &repo.work_dir),
            Some(&root.join("libs/core"))
        );
        assert!(repo_for(&repos, &root.join("readme.md")).is_none());
    }
}
