//! The texts of the flows as data: a short hash, the autostash's message, git's words for an empty
//! commit.

use flux_base::i18n::{tr, trf};
use flux_git::GitError;

pub(crate) fn short(oid: &str) -> String {
    oid.chars().take(7).collect()
}

/// What is wrong with a new tag's name; `taken` — such a tag exists and isn't to be overwritten.
pub(crate) fn check_tag_name(name: &str, taken: bool) -> Result<(), String> {
    if name.is_empty() {
        return Err(tr("Enter a tag name").to_string());
    }
    // git's rules are the same for branches and tags.
    flux_git::check_branch_name(name).map_err(|reason| tr(reason).to_string())?;
    match taken {
        true => Err(trf("Tag '{0}' already exists", &[&name])),
        false => Ok(()),
    }
}

/// The stash message a cherry-pick or revert leaves when it stopped with local changes put aside
/// (`flux_git::history`).
pub(crate) fn autostash_message(revert: bool) -> &'static str {
    if revert {
        "Flux: uncommitted changes before revert"
    } else {
        "Flux: uncommitted changes before cherry-pick"
    }
}

/// git's words for a cherry-pick or revert that has nothing to commit.
pub(crate) fn is_empty_commit(error: &GitError) -> bool {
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
    fn hashes_are_cut_to_seven() {
        assert_eq!(short("0123456789abcdef"), "0123456");
        assert_eq!(short("abc"), "abc");
    }

    #[test]
    fn a_tag_has_a_name_of_its_own_that_git_takes() {
        for good in ["v1.0.0", "release/2026-12", "сборка"] {
            assert_eq!(check_tag_name(good, false), Ok(()), "{good}");
        }
        for bad in ["", "v 1", "v~1", "-v", "v..1", "v.lock", "HEAD"] {
            assert!(check_tag_name(bad, false).is_err(), "{bad:?}");
        }
        assert_eq!(
            check_tag_name("v1.0.0", true),
            Err("Tag 'v1.0.0' already exists".to_string())
        );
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
