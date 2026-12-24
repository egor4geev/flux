//! Why a stash didn't come back.

use flux_git::GitError;

use flux_base::i18n::trf;

/// How many files are named; of the rest, their number.
const NAMED: usize = 3;

/// What to say when files of the working copy are in the way of an unstash: which ones, and what helps. `None` — it
/// failed for another reason.
pub(crate) fn in_the_way(error: &GitError) -> Option<String> {
    let blocked = flux_git::blocked_by(error)?;
    let paths: Vec<&str> = blocked
        .local
        .iter()
        .chain(&blocked.untracked)
        .map(String::as_str)
        .collect();
    if paths.is_empty() {
        return None;
    }
    let mut files = paths[..paths.len().min(NAMED)].join(", ");
    if paths.len() > NAMED {
        files = trf("{0} and {1} more", &[&files, &(paths.len() - NAMED)]);
    }
    Some(trf(
        "Your own changes are in the way: {0}. Commit or stash them first.",
        &[&files],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failed(message: &str) -> GitError {
        GitError::Failed {
            command: "stash".into(),
            message: message.into(),
        }
    }

    #[test]
    fn the_files_in_the_way_are_named() {
        let list = |paths: &[&str]| {
            let lines: String = paths.iter().map(|path| format!("\t{path}\n")).collect();
            in_the_way(&failed(&format!(
                "error: Your local changes to the following files would be overwritten by merge:\n{lines}Aborting"
            )))
        };
        assert_eq!(
            list(&["src/main.rs"]).as_deref(),
            Some("Your own changes are in the way: src/main.rs. Commit or stash them first.")
        );
        let many = list(&["a", "b", "c", "d", "e"]).unwrap();
        assert!(many.contains("a, b, c and 2 more"), "{many}");
    }

    #[test]
    fn another_failure_keeps_its_own_words() {
        assert_eq!(in_the_way(&failed("fatal: not a stash")), None);
    }
}
