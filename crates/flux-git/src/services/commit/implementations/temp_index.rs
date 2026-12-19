use crate::repo::Repo;
use crate::services::commit::TempIndex;

impl TempIndex {
    pub(in crate::services::commit) fn new(repo: &Repo) -> Self {
        let path = repo
            .git_dir
            .join(format!("flux-index-{}", std::process::id()));
        std::fs::remove_file(&path).ok();
        Self { path }
    }
}

impl Drop for TempIndex {
    fn drop(&mut self) {
        std::fs::remove_file(&self.path).ok();
    }
}
