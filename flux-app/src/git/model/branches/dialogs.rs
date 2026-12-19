//! The branch flows' logic without a window: checking a new branch's name and a new name for a
//! branch, the most common prefixes, why a checkout can't go without asking, a short hash and a
//! list of paths for a question.

use std::collections::HashSet;

use flux_git::GitError;
use gpui::SharedString;

use crate::i18n::{tr, trf};

/// How many files a question lists before "and N more".
const LISTED_FILES: usize = 8;

/// The most common prefixes of a repository's branches ("feature/", "bugfix/"), at most `limit`.
pub(in crate::git) fn common_prefixes<'a>(
    names: impl Iterator<Item = &'a str>,
    limit: usize,
) -> Vec<String> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for name in names {
        let Some((prefix, _)) = name.split_once('/') else {
            continue;
        };
        let prefix = format!("{prefix}/");
        match counts.iter_mut().find(|(known, _)| *known == prefix) {
            Some((_, count)) => *count += 1,
            None => counts.push((prefix, 1)),
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    counts
        .into_iter()
        .take(limit)
        .map(|(prefix, _)| prefix)
        .collect()
}

/// What is wrong with a new branch's name, if anything: git's rules, an existing branch (fine when
/// overwriting, but never the current one).
pub(in crate::git) fn new_branch_error(
    name: &str,
    existing: &HashSet<String>,
    current: Option<&str>,
    overwrite: bool,
) -> Option<SharedString> {
    if let Err(reason) = flux_git::check_branch_name(name) {
        return Some(tr(reason).to_string().into());
    }
    if existing.contains(name) {
        if current == Some(name) {
            return Some(trf("'{0}' is the current branch", &[&name]).into());
        }
        if !overwrite {
            return Some(trf("Branch '{0}' already exists", &[&name]).into());
        }
    }
    None
}

/// What is wrong with a new name for `old`, if anything.
pub(in crate::git) fn rename_error(
    name: &str,
    old: &str,
    existing: &HashSet<String>,
) -> Result<(), SharedString> {
    flux_git::check_branch_name(name)
        .map_err(|reason| SharedString::from(tr(reason).to_string()))?;
    if name == old {
        return Err(tr("Enter a new name").into());
    }
    if existing.contains(name) {
        return Err(trf("Branch '{0}' already exists", &[&name]).into());
    }
    Ok(())
}

/// Why checking out `name` can't go without asking: local changes or untracked files in the way
/// (a sentence for the user); none for another failure.
pub(in crate::git) fn in_the_way(error: &GitError, name: &str) -> Option<String> {
    let blocked = flux_git::blocked_by(error)?;
    if !blocked.local.is_empty() {
        Some(trf(
            "Local changes are in the way of checking out '{0}'",
            &[&name],
        ))
    } else if !blocked.untracked.is_empty() {
        Some(trf(
            "Untracked files are in the way of checking out '{0}'",
            &[&name],
        ))
    } else {
        None
    }
}

pub(in crate::git) fn short(oid: &str) -> String {
    oid.chars().take(7).collect()
}

/// Paths for a question: the first few, then "and N more".
pub(in crate::git) fn listed(paths: &[String]) -> String {
    let mut lines: Vec<String> = paths.iter().take(LISTED_FILES).cloned().collect();
    if paths.len() > LISTED_FILES {
        lines.push(trf("and {0} more", &[&(paths.len() - LISTED_FILES)]));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> HashSet<String> {
        list.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn new_branch_names_are_checked() {
        let existing = names(&["main", "feature/a"]);
        assert_eq!(
            new_branch_error("feature/b", &existing, Some("main"), false),
            None
        );
        assert!(new_branch_error("", &existing, Some("main"), false).is_some());
        assert!(new_branch_error("a b", &existing, Some("main"), false).is_some());
        // Taken: an error unless overwritten; the current branch never.
        assert!(new_branch_error("feature/a", &existing, Some("main"), false).is_some());
        assert_eq!(
            new_branch_error("feature/a", &existing, Some("main"), true),
            None
        );
        assert!(new_branch_error("main", &existing, Some("main"), true).is_some());
    }

    #[test]
    fn renames_need_a_free_new_name() {
        let existing = names(&["main", "dev"]);
        assert!(rename_error("dev2", "dev", &existing).is_ok());
        assert!(rename_error("dev", "dev", &existing).is_err());
        assert!(rename_error("main", "dev", &existing).is_err());
        assert!(rename_error("bad..name", "dev", &existing).is_err());
    }

    #[test]
    fn prefixes_are_the_most_common_first() {
        let branches = [
            "main",
            "feature/a",
            "feature/b",
            "bugfix/x",
            "jd/2026.1",
            "feature/c",
            "bugfix/y",
        ];
        assert_eq!(
            common_prefixes(branches.iter().copied(), 2),
            ["feature/", "bugfix/"]
        );
        assert!(common_prefixes(["main", "dev"].iter().copied(), 4).is_empty());
    }

    #[test]
    fn long_file_lists_are_cut() {
        let files: Vec<String> = (0..10).map(|n| format!("f{n}.rs")).collect();
        let text = listed(&files);
        assert_eq!(text.lines().count(), LISTED_FILES + 1);
        assert!(text.ends_with("and 2 more"));
    }
}
