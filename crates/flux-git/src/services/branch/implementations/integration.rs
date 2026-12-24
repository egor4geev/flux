use crate::api::MergeHow;
use crate::cli::GitError;
use crate::ops::{Outcome, head_oid, integration_outcome, rev_parse};
use crate::repo::Repo;
use crate::services::branch::merge_squashed;

/// Merges `rev` into the current branch (`git merge --no-edit`; with `autostash`, local changes are
/// stashed for the merge and come back after it — also after a merge that stops on conflicts is
/// committed or aborted).
pub fn merge(repo: &Repo, rev: &str, autostash: bool) -> Result<Outcome, GitError> {
    merge_with(repo, rev, &[], autostash)
}

/// [`merge`] the way `how` says, the local changes stashed around it. A squash that conflicts is taken back whole and
/// is an error: it has nothing to continue or to abort.
pub fn merge_as(repo: &Repo, rev: &str, how: MergeHow) -> Result<Outcome, GitError> {
    match how {
        MergeHow::Auto => merge_with(repo, rev, &[], true),
        MergeHow::AlwaysCommit => merge_with(repo, rev, &["--no-ff"], true),
        MergeHow::Squash => merge_squashed(repo, rev),
    }
}

fn merge_with(
    repo: &Repo,
    rev: &str,
    flags: &[&str],
    autostash: bool,
) -> Result<Outcome, GitError> {
    let before = head_oid(repo);
    let mut command = repo.git().no_editor().args(["merge", "--no-edit"]);
    command = command.args(flags);
    if autostash {
        command = command.arg("--autostash");
    }
    let result = command.arg(rev).output().map(drop);
    integration_outcome(repo, before.as_deref(), result)
}

/// Rebases the current branch onto `onto` — or first checks out `branch` ("Checkout and Rebase
/// onto…"); `autostash` as in [`merge`].
pub fn rebase(
    repo: &Repo,
    onto: &str,
    branch: Option<&str>,
    autostash: bool,
) -> Result<Outcome, GitError> {
    let before = match branch {
        Some(branch) => rev_parse(repo, &format!("refs/heads/{branch}")),
        None => head_oid(repo),
    };
    let mut command = repo.git().no_editor().arg("rebase");
    if autostash {
        command = command.arg("--autostash");
    }
    command = command.arg(onto);
    if let Some(branch) = branch {
        command = command.arg(branch);
    }
    let result = command.output().map(drop);
    integration_outcome(repo, before.as_deref(), result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::{abort_operation, blocked_by, operation};
    use crate::status::RepoState;
    use crate::testing::{Sandbox, branch, commit_all, git, head, oid, read, write};

    #[test]
    fn merges_tell_how_they_ended() {
        let sandbox = Sandbox::new();
        let repo = sandbox.repo("r");
        write(&repo, "a.txt", "one\ntwo\nthree\n");
        commit_all(&repo, "First");
        git(&repo, &["switch", "-q", "-c", "feature"]);
        write(&repo, "f.txt", "f\n");
        commit_all(&repo, "Feature");
        git(&repo, &["switch", "-q", "main"]);

        assert_eq!(merge(&repo, "main", false).unwrap(), Outcome::UpToDate);
        // Could move forward, and still gets a merge commit when it is asked for.
        git(&repo, &["switch", "-q", "-c", "always"]);
        assert_eq!(
            merge_as(&repo, "feature", MergeHow::AlwaysCommit).unwrap(),
            Outcome::Done
        );
        git(&repo, &["switch", "-q", "main"]);
        assert_eq!(
            merge(&repo, "feature", false).unwrap(),
            Outcome::FastForward
        );
        // Diverged, different files: a merge commit.
        git(&repo, &["switch", "-q", "-c", "side", "HEAD~1"]);
        write(&repo, "s.txt", "s\n");
        commit_all(&repo, "Side");
        git(&repo, &["switch", "-q", "main"]);
        assert_eq!(merge(&repo, "side", false).unwrap(), Outcome::Done);
        assert_eq!(
            git(&repo, &["rev-list", "--parents", "-n1", "HEAD"])
                .split_whitespace()
                .count(),
            3
        );

        // The same line changed on both sides: conflicts, the merge in progress.
        git(&repo, &["switch", "-q", "-c", "clash"]);
        write(&repo, "a.txt", "one\nclash\nthree\n");
        commit_all(&repo, "Clash");
        git(&repo, &["switch", "-q", "main"]);
        write(&repo, "a.txt", "one\nmain\nthree\n");
        commit_all(&repo, "Main");
        let before = head(&repo);
        assert_eq!(merge(&repo, "clash", false).unwrap(), Outcome::Conflicts);
        let op = operation(&repo);
        assert_eq!(op.state, RepoState::Merging);
        assert_eq!(op.incoming_name.as_deref(), Some("clash"));
        assert_eq!(op.incoming, Some(oid(&repo, "clash")));
        assert!(op.message.unwrap().starts_with("Merge branch 'clash'"));
        abort_operation(&repo, RepoState::Merging).unwrap();
        assert_eq!(operation(&repo).state, RepoState::Normal);
        assert_eq!(head(&repo), before);

        // An untracked file in the way stops a merge; local changes come along with the autostash.
        git(&repo, &["switch", "-q", "-c", "more", "feature"]);
        write(&repo, "m.txt", "m\n");
        commit_all(&repo, "More");
        git(&repo, &["switch", "-q", "main"]);
        write(&repo, "a.txt", "one\nlocal\nthree\n");
        assert_eq!(merge(&repo, "feature", false).unwrap(), Outcome::UpToDate);
        write(&repo, "m.txt", "untracked\n");
        let error = merge(&repo, "more", true).unwrap_err();
        assert_eq!(
            blocked_by(&error).map(|blocked| blocked.untracked),
            Some(vec!["m.txt".to_string()])
        );
        std::fs::remove_file(repo.absolute("m.txt")).unwrap();
        assert_eq!(merge(&repo, "more", true).unwrap(), Outcome::Done);
        assert_eq!(read(&repo, "a.txt"), "one\nlocal\nthree\n");
    }

    #[test]
    fn rebases_continue_skip_and_abort() {
        let sandbox = Sandbox::new();
        let repo = sandbox.repo("r");
        write(&repo, "a.txt", "one\ntwo\nthree\n");
        let first = commit_all(&repo, "First");
        git(&repo, &["switch", "-q", "-c", "feature"]);
        write(&repo, "a.txt", "one\nfeature\nthree\n");
        commit_all(&repo, "Feature 1");
        write(&repo, "f.txt", "f\n");
        commit_all(&repo, "Feature 2");
        git(&repo, &["switch", "-q", "main"]);
        assert_eq!(
            rebase(&repo, "feature", None, false).unwrap(),
            Outcome::FastForward
        );
        git(&repo, &["reset", "-q", "--hard", "HEAD~2"]);
        write(&repo, "a.txt", "one\nmain\nthree\n");
        let main = commit_all(&repo, "Main");
        assert_eq!(
            rebase(&repo, "main", None, false).unwrap(),
            Outcome::UpToDate
        );

        // Checkout and rebase: feature onto main, conflicting in its first commit.
        assert_eq!(
            rebase(&repo, "main", Some("feature"), false).unwrap(),
            Outcome::Conflicts
        );
        let op = operation(&repo);
        assert_eq!(op.state, RepoState::Rebasing);
        assert_eq!(op.rebase_branch.as_deref(), Some("feature"));
        assert_eq!(op.rebase_onto.as_deref(), Some(main.as_str()));
        assert_eq!(op.step, Some((1, 2)));
        assert!(op.stopped_at.is_some());
        crate::conflict::mark_resolved(&repo, "a.txt", Some(b"one\nboth\nthree\n")).unwrap();
        assert_eq!(
            crate::ops::continue_operation(&repo, RepoState::Rebasing).unwrap(),
            Outcome::Done
        );
        assert_eq!(operation(&repo).state, RepoState::Normal);
        assert_eq!(branch(&repo), "feature");
        assert_eq!(read(&repo, "a.txt"), "one\nboth\nthree\n");
        assert_eq!(
            git(&repo, &["log", "--format=%s", "main.."])
                .lines()
                .collect::<Vec<_>>(),
            ["Feature 2", "Feature 1"]
        );

        // Skip and abort.
        git(&repo, &["switch", "-q", "-c", "again", &first]);
        let again = head(&repo);
        write(&repo, "a.txt", "one\nagain\nthree\n");
        commit_all(&repo, "Again");
        assert_eq!(
            rebase(&repo, "main", None, false).unwrap(),
            Outcome::Conflicts
        );
        assert_eq!(crate::ops::skip_commit(&repo).unwrap(), Outcome::Done);
        assert_eq!(head(&repo), main, "the only commit was skipped");
        git(&repo, &["reset", "-q", "--hard", &again]);
        write(&repo, "a.txt", "one\nagain\nthree\n");
        let tip = commit_all(&repo, "Again");
        assert_eq!(
            rebase(&repo, "main", None, false).unwrap(),
            Outcome::Conflicts
        );
        abort_operation(&repo, RepoState::Rebasing).unwrap();
        assert_eq!(head(&repo), tip);
        assert_eq!(branch(&repo), "again");

        // A dirty working tree stops a rebase without the autostash.
        write(&repo, "f2.txt", "x\n");
        git(&repo, &["add", "f2.txt"]);
        let error = rebase(&repo, "main", None, false).unwrap_err();
        assert!(
            blocked_by(&error).is_some_and(|blocked| blocked.dirty),
            "{error:?}"
        );
        assert_eq!(
            rebase(&repo, "main", None, true).unwrap(),
            Outcome::Conflicts
        );
        abort_operation(&repo, RepoState::Rebasing).unwrap();
        assert!(
            std::path::Path::new(&repo.absolute("f2.txt")).exists(),
            "the autostash is back"
        );
    }
}
