//! Merging a branch as one commit: git only prepares it (`merge --squash`), the commit is ours. Nothing is left halfway:
//! what doesn't work out is taken back, and the local changes come back in any case.

use crate::cli::GitError;
use crate::ops::{Outcome, has_unmerged, rev_parse};
use crate::repo::Repo;

const STASH: &str = "refs/stash";

pub(in crate::services::branch) fn merge_squashed(
    repo: &Repo,
    rev: &str,
) -> Result<Outcome, GitError> {
    let message = message(repo, rev)?;
    let Some(message) = message else {
        return Ok(Outcome::UpToDate);
    };
    let before = rev_parse(repo, STASH);
    run(
        repo,
        &["stash", "push", "--quiet", "--message", "autostash"],
    )?;
    let stashed = rev_parse(repo, STASH) != before;
    let result = squash(repo, rev, &message);
    if result.is_err() {
        // A conflict or a hook that said no: back to HEAD, there was nothing else in the tree.
        run(repo, &["reset", "--quiet", "--merge"])?;
    }
    let back = match stashed {
        true => run(repo, &["stash", "pop", "--quiet"]),
        false => Ok(()),
    };
    let outcome = result?;
    if has_unmerged(repo) {
        return Ok(Outcome::Conflicts);
    }
    back.map(|()| outcome)
}

fn squash(repo: &Repo, rev: &str, message: &str) -> Result<Outcome, GitError> {
    run(repo, &["merge", "--squash", "--quiet", rev])?;
    if run(repo, &["diff", "--cached", "--quiet"]).is_ok() {
        return Ok(Outcome::UpToDate);
    }
    run(repo, &["commit", "--quiet", "--message", message])?;
    Ok(Outcome::Done)
}

/// The message of the one commit: the branch's own when it has a single commit, otherwise the list of them; `None` —
/// the branch has nothing new.
fn message(repo: &Repo, rev: &str) -> Result<Option<String>, GitError> {
    let range = format!("HEAD..{rev}");
    let log = |format: &str| {
        repo.git()
            .read_only()
            .args(["log", "--reverse", "--no-merges", format, &range])
            .output_string()
    };
    let subjects = log("--format=%s")?;
    let subjects: Vec<&str> = subjects.lines().filter(|line| !line.is_empty()).collect();
    if subjects.len() == 1 {
        return log("--format=%B").map(|message| Some(message.trim_end().to_string()));
    }
    let new = repo
        .git()
        .read_only()
        .args(["rev-list", "--count", &range])
        .output_string()?;
    if new.trim() == "0" {
        return Ok(None);
    }
    let list: Vec<String> = subjects.iter().map(|line| format!("- {line}")).collect();
    Ok(Some(format!("Squash '{rev}'\n\n{}", list.join("\n"))))
}

fn run(repo: &Repo, args: &[&str]) -> Result<(), GitError> {
    repo.git().no_editor().args(args).output().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Sandbox, commit_all, git, head, read, write};

    fn log(repo: &Repo) -> Vec<String> {
        let log = repo.git().args(["log", "--format=%s"]).output_string();
        log.unwrap().lines().map(str::to_string).collect()
    }

    fn branched(sandbox: &Sandbox) -> Repo {
        let repo = sandbox.repo("r");
        write(&repo, "a.txt", "one\ntwo\nthree\n");
        write(&repo, "b.txt", "b\n");
        commit_all(&repo, "First");
        git(&repo, &["switch", "-q", "-c", "feature"]);
        write(&repo, "a.txt", "one\nTWO\nthree\n");
        commit_all(&repo, "Louder");
        write(&repo, "n.txt", "n\n");
        commit_all(&repo, "New file");
        git(&repo, &["switch", "-q", "main"]);
        repo
    }

    #[test]
    fn a_branch_becomes_one_commit_and_local_changes_stay() {
        let sandbox = Sandbox::new();
        let repo = branched(&sandbox);
        write(&repo, "b.txt", "mine\n");
        assert_eq!(merge_squashed(&repo, "feature").unwrap(), Outcome::Done);
        assert_eq!(log(&repo), ["Squash 'feature'", "First"]);
        assert_eq!(read(&repo, "a.txt"), "one\nTWO\nthree\n");
        // The local change came back, and it isn't in the commit.
        assert_eq!(read(&repo, "b.txt"), "mine\n");
        let committed = repo.git().args(["show", "HEAD:b.txt"]).output_string();
        assert_eq!(committed.unwrap().trim(), "b");
        assert_eq!(rev_parse(&repo, STASH), None);
        // The same once more: there is nothing new in the files.
        assert_eq!(merge_squashed(&repo, "feature").unwrap(), Outcome::UpToDate);
        assert_eq!(merge_squashed(&repo, "main").unwrap(), Outcome::UpToDate);
        assert_eq!(read(&repo, "b.txt"), "mine\n");
    }

    #[test]
    fn a_conflict_is_taken_back_whole() {
        let sandbox = Sandbox::new();
        let repo = branched(&sandbox);
        write(&repo, "a.txt", "one\ndos\nthree\n");
        commit_all(&repo, "Spanish");
        write(&repo, "b.txt", "mine\n");
        let before = head(&repo);
        assert!(merge_squashed(&repo, "feature").is_err());
        assert_eq!(head(&repo), before);
        assert!(!has_unmerged(&repo));
        assert_eq!(read(&repo, "a.txt"), "one\ndos\nthree\n");
        assert_eq!(read(&repo, "b.txt"), "mine\n");
        assert_eq!(rev_parse(&repo, STASH), None);
    }
}
