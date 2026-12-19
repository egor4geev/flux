//! The branch of a directory read straight from `.git/HEAD`: the text of `HEAD` → the branch (the
//! file is read by `services::repo_jobs::read_branch`).

use gpui::SharedString;

/// The branch a `HEAD` file's text names: `ref: refs/heads/main` → "main"; a detached HEAD gives
/// the first 7 characters of the hash.
pub(in crate::git) fn branch_from_head(head: &str) -> Option<SharedString> {
    let head = head.trim();
    match head.strip_prefix("ref:") {
        Some(reference) => {
            let reference = reference.trim();
            let name = reference.strip_prefix("refs/heads/").unwrap_or(reference);
            Some(name.to_string().into())
        }
        None if head.len() >= 7 => Some(head[..7].to_string().into()),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branch_comes_from_head() {
        let branch = |head: &str| branch_from_head(head).map(|b| b.to_string());
        assert_eq!(branch("ref: refs/heads/main\n").as_deref(), Some("main"));
        assert_eq!(
            branch("ref: refs/heads/feature/x").as_deref(),
            Some("feature/x")
        );
        assert_eq!(branch("4d7de13a9f00c0ffee\n").as_deref(), Some("4d7de13"));
        assert_eq!(branch(""), None);
    }
}
