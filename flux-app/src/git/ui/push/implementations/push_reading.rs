//! What a push would send: the repository's branch, its upstream, the outgoing commits.

use flux_git::{CommitInfo, GitError, Remote, Repo};

use crate::git::ui::push::Loaded;

/// Reads a repository for the dialog: remotes, the chosen remote (asked for, otherwise the
/// upstream's, otherwise `origin`, otherwise the first), the target branch (asked for, otherwise
/// the upstream's, otherwise the local branch's name), whether the remote has it, and the commits.
pub(in crate::git::ui::push) fn read_repo(
    repo: &Repo,
    branch: &str,
    local_rev: &str,
    upstream: Option<&str>,
    chosen: Option<&str>,
    target: Option<String>,
) -> Loaded {
    let remotes = match flux_git::remotes(repo) {
        Ok(remotes) => remotes,
        Err(err) => {
            return Loaded {
                remotes: Vec::new(),
                remote: None,
                target: target.unwrap_or_else(|| branch.to_string()),
                exists: true,
                commits: Vec::new(),
                error: Some(err.to_string()),
            };
        }
    };
    let (upstream_remote, upstream_branch) = upstream
        .and_then(|upstream| split_upstream(upstream, &remotes))
        .unzip();
    let remote = chosen
        .and_then(|name| remotes.iter().position(|remote| remote.name == name))
        .or_else(|| {
            upstream_remote
                .as_deref()
                .and_then(|name| remotes.iter().position(|remote| remote.name == name))
        })
        .or_else(|| remotes.iter().position(|remote| remote.name == "origin"))
        .or((!remotes.is_empty()).then_some(0));
    let target = target
        .or(upstream_branch)
        .unwrap_or_else(|| branch.to_string());
    let Some(name) = remote.map(|at| remotes[at].name.clone()) else {
        return Loaded {
            remotes,
            remote: None,
            target,
            exists: true,
            commits: Vec::new(),
            error: None,
        };
    };
    let exists = repo
        .git()
        .read_only()
        .args([
            "rev-parse",
            "--verify",
            "-q",
            &format!("refs/remotes/{name}/{}", target.trim()),
        ])
        .output()
        .is_ok();
    let outgoing = match local_rev {
        "HEAD" => flux_git::outgoing(repo, &name, target.trim()),
        _ => outgoing_from(repo, local_rev, &name, target.trim()),
    };
    let (commits, error) = match outgoing {
        Ok(commits) => (commits, None),
        Err(err) => (Vec::new(), Some(err.to_string())),
    };
    Loaded {
        remotes,
        remote,
        target,
        exists,
        commits,
        error,
    }
}

/// `origin/feature/x` → (`origin`, `feature/x`), by the remotes that exist (a remote's name may
/// not contain `/`, but a branch's may).
fn split_upstream(upstream: &str, remotes: &[Remote]) -> Option<(String, String)> {
    remotes.iter().find_map(|remote| {
        let branch = upstream.strip_prefix(&remote.name)?.strip_prefix('/')?;
        Some((remote.name.clone(), branch.to_string()))
    })
}

/// The commits a push of `local_rev` (a branch that isn't checked out) to `remote/remote_branch`
/// would send, newest first — as `flux_git::outgoing` does for HEAD.
fn outgoing_from(
    repo: &Repo,
    local_rev: &str,
    remote: &str,
    remote_branch: &str,
) -> Result<Vec<CommitInfo>, GitError> {
    let target = format!("refs/remotes/{remote}/{remote_branch}");
    let exists = repo
        .git()
        .read_only()
        .args(["rev-parse", "--verify", "-q", &target])
        .output()
        .is_ok();
    let command = repo.git().read_only().args([
        "log",
        "--format=%H%x00%h%x00%s%x00%an%x00%ct%x00",
        local_rev,
    ]);
    let command = if exists {
        command.arg(format!("^{target}"))
    } else {
        command.args(["--not", &format!("--remotes={remote}")])
    };
    let output = command.output_string()?;
    let fields: Vec<&str> = output.split('\0').collect();
    Ok(fields
        .chunks(5)
        .filter(|chunk| chunk.len() == 5 && !chunk[0].trim().is_empty())
        .map(|chunk| CommitInfo {
            oid: chunk[0].trim().to_string(),
            short: chunk[1].to_string(),
            summary: chunk[2].to_string(),
            author: chunk[3].to_string(),
            time: chunk[4].trim().parse().unwrap_or(0),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::ui::push::is_rejected;

    fn remote(name: &str) -> Remote {
        Remote {
            name: name.into(),
            url: String::new(),
        }
    }

    #[test]
    fn upstreams_split_by_the_remotes_that_exist() {
        let remotes = vec![remote("origin"), remote("my-fork")];
        assert_eq!(
            split_upstream("origin/feature/x", &remotes),
            Some(("origin".into(), "feature/x".into()))
        );
        assert_eq!(
            split_upstream("my-fork/main", &remotes),
            Some(("my-fork".into(), "main".into()))
        );
        assert_eq!(split_upstream("gone/main", &remotes), None);
    }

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
