//! How many lines a change adds and removes, file by file (`--numstat`).

use std::collections::HashMap;

use crate::cli::GitError;
use crate::repo::Repo;

/// Lines added and removed by the path a file has after the change; a binary file isn't there.
pub type LineCounts = HashMap<String, (usize, usize)>;

/// The lines a commit changed against its first parent (a root commit adds everything it has): one call of git.
pub fn commit_line_counts(repo: &Repo, oid: &str) -> Result<LineCounts, GitError> {
    let parent = format!("{oid}^1");
    let has_parent = repo
        .git()
        .read_only()
        .args(["rev-parse", "--verify", "-q", &parent])
        .output()
        .is_ok();
    let command =
        repo.git()
            .read_only()
            .args(["diff-tree", "-r", "-z", "-M", "--numstat", "--no-commit-id"]);
    let command = match has_parent {
        true => command.args([parent.as_str(), oid]),
        false => command.args(["--root", oid]),
    };
    Ok(parse_numstat(&command.output_string()?))
}

/// The lines changed between two revisions; `to` is `None` — up to the working tree.
pub fn line_counts(repo: &Repo, from: &str, to: Option<&str>) -> Result<LineCounts, GitError> {
    let output = repo
        .git()
        .read_only()
        .args(["diff", "--numstat", "-z", "-M", "--no-ext-diff", from])
        .args(to)
        .arg("--")
        .output_string()?;
    Ok(parse_numstat(&output))
}

/// Parses `--numstat -z`: "added TAB removed TAB path NUL"; a renamed file has an empty path there, and then its old
/// and new ones, each with its NUL. A binary file has dashes for numbers.
pub(crate) fn parse_numstat(output: &str) -> LineCounts {
    let mut counts = LineCounts::new();
    let mut fields = output.split('\0');
    while let Some(field) = fields.next() {
        let mut parts = field.splitn(3, '\t');
        let (Some(added), Some(removed), Some(path)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let path = if path.is_empty() {
            fields.next();
            fields.next().unwrap_or_default()
        } else {
            path
        };
        if let (Ok(added), Ok(removed)) = (added.trim().parse(), removed.parse()) {
            counts.insert(path.to_string(), (added, removed));
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Sandbox, commit_all, git, write};

    #[test]
    fn numbers_renames_and_binary_files_are_read() {
        let counts = parse_numstat(
            "3\t1\tsrc/a b.rs\0-\t-\tlogo.png\x002\t0\t\0old/имя.rs\0new/имя.rs\x000\t7\tgone\tx.txt\0",
        );
        assert_eq!(counts.len(), 3);
        assert_eq!(counts["src/a b.rs"], (3, 1));
        assert_eq!(counts["new/имя.rs"], (2, 0));
        // A tab in the name belongs to it.
        assert_eq!(counts["gone\tx.txt"], (0, 7));
        assert!(parse_numstat("").is_empty());
        assert!(parse_numstat("nonsense\0").is_empty());
    }

    #[test]
    fn a_commit_a_root_and_the_working_tree_are_counted() {
        let sandbox = Sandbox::new();
        let repo = sandbox.repo("r");
        write(&repo, "old.txt", "a\nb\nc\nd\ne\nf\n");
        let root = commit_all(&repo, "Root");
        git(&repo, &["mv", "old.txt", "new.txt"]);
        write(&repo, "new.txt", "a\nb\nc\nd\ne\nF\ng\n");
        let second = commit_all(&repo, "Second");
        assert_eq!(commit_line_counts(&repo, &root).unwrap()["old.txt"], (6, 0));
        assert_eq!(
            commit_line_counts(&repo, &second).unwrap()["new.txt"],
            (2, 1)
        );
        write(&repo, "new.txt", "a\n");
        let counts = line_counts(&repo, &second, None).unwrap();
        assert_eq!(counts["new.txt"], (0, 6));
        let counts = line_counts(&repo, &root, Some(&second)).unwrap();
        assert_eq!(counts["new.txt"], (2, 1));
    }
}
