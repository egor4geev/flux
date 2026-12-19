//! The texts of the flows as data: a short hash, the autostash's message, git's words for an empty
//! commit.

use flux_git::GitError;

pub(in crate::git) fn short(oid: &str) -> String {
    oid.chars().take(8).collect()
}

/// The stash message a cherry-pick or revert leaves when it stopped with local changes put aside
/// (`flux_git::history`).
pub(in crate::git) fn autostash_message(revert: bool) -> &'static str {
    if revert {
        "Flux: uncommitted changes before revert"
    } else {
        "Flux: uncommitted changes before cherry-pick"
    }
}

/// git's words for a cherry-pick or revert that has nothing to commit.
pub(in crate::git) fn is_empty_commit(error: &GitError) -> bool {
    error.details().is_some_and(|text| {
        text.contains("is now empty")
            || text.contains("nothing to commit")
            || text.contains("allow-empty")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_are_cut_to_eight() {
        assert_eq!(short("0123456789abcdef"), "01234567");
        assert_eq!(short("abc"), "abc");
    }

    #[test]
    fn empty_commits_are_told_by_git_s_words() {
        let error = |message: &str| GitError::Failed {
            command: "git cherry-pick".into(),
            message: message.into(),
        };
        assert!(is_empty_commit(&error(
            "The previous cherry-pick is now empty"
        )));
        assert!(is_empty_commit(&error(
            "nothing to commit, working tree clean"
        )));
        assert!(!is_empty_commit(&error(
            "CONFLICT (content): Merge conflict in a.rs"
        )));
    }
}
