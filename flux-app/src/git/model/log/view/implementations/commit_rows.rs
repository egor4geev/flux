//! The rows of commits as data: rows that moved, new commits, the most frequent authors.

use std::collections::{HashMap, HashSet};

use flux_git::LogCommit;

/// Where each row of `old` is among `new`, by commit: `None` for a commit that is gone.
pub(in crate::git) fn moved_rows(old: &[LogCommit], new: &[LogCommit]) -> Vec<Option<usize>> {
    let at: HashMap<&str, usize> = new
        .iter()
        .enumerate()
        .map(|(index, commit)| (commit.oid.as_str(), index))
        .collect();
    old.iter()
        .map(|commit| at.get(commit.oid.as_str()).copied())
        .collect()
}

/// The commits of `new` that `old` doesn't have, in their order.
pub(in crate::git) fn new_commits<'a>(old: &[LogCommit], new: &'a [LogCommit]) -> Vec<&'a str> {
    let known: HashSet<&str> = old.iter().map(|commit| commit.oid.as_str()).collect();
    new.iter()
        .map(|commit| commit.oid.as_str())
        .filter(|oid| !known.contains(oid))
        .collect()
}

/// The authors of `commits`, the most frequent first (at most 12).
pub(in crate::git) fn frequent_authors(commits: &[LogCommit]) -> Vec<String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for commit in commits {
        *counts.entry(commit.author.as_str()).or_default() += 1;
    }
    let mut authors: Vec<(&str, usize)> = counts.into_iter().collect();
    authors.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    authors
        .into_iter()
        .take(12)
        .map(|(author, _)| author.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commits(oids: &[&str]) -> Vec<LogCommit> {
        oids.iter()
            .map(|oid| LogCommit {
                oid: oid.to_string(),
                parents: Vec::new(),
                summary: String::new(),
                author: String::new(),
                author_email: String::new(),
                author_time: 0,
                committer: String::new(),
                commit_time: 0,
            })
            .collect()
    }

    #[test]
    fn a_reading_that_replaces_the_rows_finds_their_commits() {
        // A commit on top, `b` amended into `b2`, `d` fetched in between.
        let old = commits(&["a", "b", "c"]);
        let new = commits(&["n", "a", "b2", "d", "c"]);
        assert_eq!(moved_rows(&old, &new), [Some(1), None, Some(4)]);
        assert_eq!(new_commits(&old, &new), ["n", "b2", "d"]);
        assert!(new_commits(&new, &new).is_empty(), "a refresh with no news");
    }

    #[test]
    fn the_most_frequent_authors_come_first() {
        let mut list = commits(&["a", "b", "c", "d"]);
        for (commit, author) in list.iter_mut().zip(["Bo", "Al", "Bo", "Cy"]) {
            commit.author = author.into();
        }
        assert_eq!(frequent_authors(&list), ["Bo", "Al", "Cy"]);
    }
}
