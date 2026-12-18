use std::path::{Path, PathBuf};

use crate::repo::Repo;
use crate::services::watch::{Classifier, RepoEvent, relevant_git_path};

impl Classifier {
    pub(in crate::services::watch) fn new(repo: &Repo) -> Self {
        let mut git_dirs = vec![repo.git_dir.clone()];
        if repo.common_dir != repo.git_dir {
            git_dirs.push(repo.common_dir.clone());
        }
        let real = [&repo.work_dir]
            .into_iter()
            .chain(&git_dirs)
            .filter_map(|dir| {
                let real = flux_platform::path_style::canonicalize(dir).ok()?;
                (real != *dir).then(|| (real, dir.clone()))
            })
            .collect();
        Self {
            work_dir: repo.work_dir.clone(),
            git_dirs,
            real,
        }
    }

    pub(in crate::services::watch) fn classify(&self, paths: &[PathBuf]) -> Option<RepoEvent> {
        let mut work = Vec::new();
        let mut git = false;
        for path in paths {
            let path = self.unreal(path);
            if let Some(rest) = self
                .git_dirs
                .iter()
                .find_map(|dir| path.strip_prefix(dir).ok())
            {
                git |= relevant_git_path(rest);
            } else if let Ok(rest) = path.strip_prefix(&self.work_dir) {
                // `.git` of a plain repository is inside the working tree: handled above.
                if rest.file_name().is_some_and(|name| name == ".DS_Store") {
                    continue;
                }
                work.push(path.clone());
            }
        }
        if git {
            Some(RepoEvent::Git)
        } else if !work.is_empty() {
            Some(RepoEvent::WorkTree(work))
        } else {
            None
        }
    }

    fn unreal(&self, path: &Path) -> PathBuf {
        for (real, given) in &self.real {
            if let Ok(rest) = path.strip_prefix(real) {
                return given.join(rest);
            }
        }
        path.to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classifier() -> Classifier {
        Classifier {
            work_dir: PathBuf::from("/p"),
            git_dirs: vec![PathBuf::from("/p/.git")],
            real: vec![(PathBuf::from("/private/p"), PathBuf::from("/p"))],
        }
    }

    #[test]
    fn events_are_sorted_into_work_tree_and_git() {
        let c = classifier();
        let paths = |list: &[&str]| list.iter().map(PathBuf::from).collect::<Vec<_>>();
        assert_eq!(
            c.classify(&paths(&["/p/src/a.rs"])),
            Some(RepoEvent::WorkTree(paths(&["/p/src/a.rs"])))
        );
        assert_eq!(
            c.classify(&paths(&["/private/p/b.rs"])),
            Some(RepoEvent::WorkTree(paths(&["/p/b.rs"])))
        );
        assert_eq!(c.classify(&paths(&["/p/.git/index"])), Some(RepoEvent::Git));
        assert_eq!(
            c.classify(&paths(&["/p/.git/refs/heads/main"])),
            Some(RepoEvent::Git)
        );
        assert_eq!(c.classify(&paths(&["/p/.git/index.lock"])), None);
        assert_eq!(c.classify(&paths(&["/p/.git/objects/ab/cdef"])), None);
        assert_eq!(c.classify(&paths(&["/p/.git/flux-index-42"])), None);
        assert_eq!(c.classify(&paths(&["/p/.DS_Store"])), None);
        assert_eq!(c.classify(&paths(&["/elsewhere/x"])), None);
    }
}
