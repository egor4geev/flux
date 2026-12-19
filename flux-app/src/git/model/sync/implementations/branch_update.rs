//! Whether git refused to update a branch because it has diverged.

use flux_git::GitError;

/// git refused to move a branch because it has diverged ("non-fast-forward", "rejected").
pub(in crate::git) fn is_diverged(error: &GitError) -> bool {
    let text = error.details().unwrap_or_default().to_lowercase();
    text.contains("non-fast-forward") || text.contains("[rejected]") || text.contains("diverged")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diverged_branches_are_told_apart() {
        let error = |message: &str| GitError::Failed {
            command: "git fetch".into(),
            message: message.into(),
        };
        assert!(is_diverged(&error(
            " ! [rejected]        main       -> main  (non-fast-forward)"
        )));
        assert!(!is_diverged(&error("fatal: couldn't find remote ref x")));
    }
}
