use std::path::{Component, Path, PathBuf};

use crate::cli::GitCommand;
use crate::services::repo::Repo;

impl Repo {
    /// The repository whose working tree contains `path` (a file or a directory, existing or not:
    /// its nearest existing ancestor is asked). `None` outside any repository, or inside a `.git`
    /// directory, or without git.
    pub fn discover(path: &Path) -> Option<Repo> {
        let dir = path.ancestors().find(|dir| dir.is_dir())?;
        let output = GitCommand::new(dir)
            .read_only()
            .args([
                "rev-parse",
                "--show-toplevel",
                "--absolute-git-dir",
                "--git-common-dir",
            ])
            .output_string()
            .ok()?;
        let mut lines = output.lines();
        let work_dir = PathBuf::from(lines.next()?.trim());
        let git_dir = PathBuf::from(lines.next()?.trim());
        let common = PathBuf::from(lines.next()?.trim());
        if work_dir.as_os_str().is_empty() {
            return None;
        }
        // `--git-common-dir` is relative to the directory asked from, when it isn't absolute.
        let common_dir = if common.is_absolute() {
            common
        } else {
            dir.join(common)
        };
        let canonical =
            |path: PathBuf| flux_platform::path_style::canonicalize(&path).unwrap_or(path);
        Some(Repo {
            work_dir: canonical(work_dir),
            git_dir: canonical(git_dir),
            common_dir: canonical(common_dir),
        })
    }

    /// A git command that runs in the working tree.
    pub fn git(&self) -> GitCommand {
        GitCommand::new(&self.work_dir)
    }

    /// `path` (absolute) relative to the working tree, with `/` separators, as git prints and takes
    /// paths; `None` outside the working tree.
    pub fn relative(&self, path: &Path) -> Option<String> {
        let rest = path.strip_prefix(&self.work_dir).ok()?;
        let parts: Vec<String> = rest
            .components()
            .map(|part| match part {
                Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect::<Option<_>>()?;
        Some(parts.join("/"))
    }

    /// A path as git prints it (relative, `/`) → absolute, in the system's separators.
    pub fn absolute(&self, relative: &str) -> PathBuf {
        flux_platform::join_slashed(&self.work_dir, relative)
    }

    /// Whether `path` is inside this repository's working tree.
    pub fn contains(&self, path: &Path) -> bool {
        path.starts_with(&self.work_dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::repo::tests::init_repo;
    use std::fs;

    #[test]
    fn a_repository_is_found_from_inside() {
        let dir = tempfile::tempdir().unwrap();
        let root = flux_platform::path_style::canonicalize(dir.path()).unwrap();
        let repo = init_repo(&root);
        assert_eq!(repo.work_dir, root);
        assert_eq!(repo.git_dir, root.join(".git"));
        assert_eq!(repo.common_dir, root.join(".git"));
        fs::create_dir_all(root.join("src/deep")).unwrap();
        let inner = Repo::discover(&root.join("src/deep/missing.rs")).unwrap();
        assert_eq!(inner, repo);
        assert_eq!(
            repo.relative(&root.join("src/deep/a.rs")).as_deref(),
            Some("src/deep/a.rs")
        );
        assert_eq!(repo.relative(Path::new("/elsewhere/a.rs")), None);
        assert_eq!(repo.absolute("src/a.rs"), root.join("src/a.rs"));
    }
}
