//! A rejected push told from other failures.

use flux_git::GitError;

/// A push the remote refused because it has commits the branch doesn't (not a permission or a
/// hook problem): the crate puts the porcelain `[rejected] (fetch first)` line into the error, and
/// git's hints from stderr follow ("Updates were rejected because the remote contains work…").
pub(in crate::git) fn is_rejected(error: &GitError) -> bool {
    // Hints wrap: "…the tip of your current branch is behind\nhint: its remote counterpart."
    let text = error.details().unwrap_or_default().replace("\nhint: ", " ");
    let refused = text.contains("[rejected]") || text.contains("Updates were rejected");
    refused
        && (text.contains("fetch first")
            || text.contains("non-fast-forward")
            || text.contains("remote contains work")
            || text.contains("behind its remote"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejected_pushes_are_told_from_other_failures() {
        let error = |message: &str| GitError::Failed {
            command: "git push".into(),
            message: message.into(),
        };
        assert!(is_rejected(&error(
            "To ../remote.git\n ! [rejected]        main -> main (fetch first)\nerror: failed to push some refs"
        )));
        assert!(is_rejected(&error(
            " ! [rejected]        main -> main (non-fast-forward)"
        )));
        // git push --porcelain: the hints of stderr.
        assert!(is_rejected(&error(
            "error: failed to push some refs to '../remote.git'\nhint: Updates were rejected because the remote contains work that you do not\nhint: have locally."
        )));
        assert!(is_rejected(&error(
            "hint: Updates were rejected because the tip of your current branch is behind\nhint: its remote counterpart."
        )));
        assert!(!is_rejected(&error(
            " ! [remote rejected] main -> main (pre-receive hook declined)"
        )));
        assert!(!is_rejected(&error("fatal: Authentication failed")));
    }
}
