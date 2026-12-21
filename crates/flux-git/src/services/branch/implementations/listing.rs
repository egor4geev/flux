use crate::cli::GitError;
use crate::repo::Repo;
use crate::services::branch::{Ref, RefKind, Refs};

/// How many recent branches [`refs`] lists.
pub const RECENT_LIMIT: usize = 5;

/// The fields of a ref for `for-each-ref`, NUL-separated (a line per ref): the full name, the
/// object, the commit an annotated tag points to, the symref target (a remote's `HEAD`), the
/// upstream and how far apart it is, the HEAD mark, the date and the subject.
const REF_FORMAT: &str = "--format=%(refname)%00%(objectname)%00%(*objectname)%00%(symref)%00\
    %(upstream:short)%00%(upstream:track,nobracket)%00%(HEAD)%00%(creatordate:unix)%00%(subject)";

/// Reads the branches, tags, remotes and recent branches (`for-each-ref`, the HEAD reflog).
pub fn refs(repo: &Repo) -> Result<Refs, GitError> {
    let remotes = remote_names(repo)?;
    let output = repo
        .git()
        .read_only()
        .args([
            "for-each-ref",
            "--sort=refname",
            REF_FORMAT,
            "refs/heads",
            "refs/remotes",
            "refs/tags",
        ])
        .output_string()?;
    let mut refs = parse_refs(&output, &remotes);
    let current = refs.current().map(|branch| branch.name.clone());
    refs.recent = recent_branches(repo, &refs.local, current.as_deref());
    refs.remotes = remotes;
    Ok(refs)
}

fn remote_names(repo: &Repo) -> Result<Vec<String>, GitError> {
    let output = repo.git().read_only().arg("remote").output_string()?;
    Ok(output
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect())
}

/// Parses `for-each-ref` output in [`REF_FORMAT`]; the remote of a remote branch is the longest
/// remote name it starts with (a branch name may have slashes).
fn parse_refs(output: &str, remotes: &[String]) -> Refs {
    let mut refs = Refs::default();
    for line in output.lines() {
        let fields: Vec<&str> = line.split('\0').collect();
        let [
            refname,
            oid,
            peeled,
            symref,
            upstream,
            track,
            head,
            time,
            subject,
        ] = fields[..]
        else {
            continue;
        };
        if !symref.is_empty() {
            continue;
        }
        let (ahead, behind, gone) = parse_track(track);
        let (kind, name, remote) = if let Some(name) = refname.strip_prefix("refs/heads/") {
            (RefKind::Local, name, None)
        } else if let Some(name) = refname.strip_prefix("refs/remotes/") {
            let remote = remotes
                .iter()
                .filter(|remote| {
                    name.strip_prefix(remote.as_str())
                        .is_some_and(|rest| rest.starts_with('/'))
                })
                .max_by_key(|remote| remote.len())
                .cloned()
                .or_else(|| name.split_once('/').map(|(remote, _)| remote.to_string()));
            (RefKind::Remote, name, remote)
        } else if let Some(name) = refname.strip_prefix("refs/tags/") {
            (RefKind::Tag, name, None)
        } else {
            continue;
        };
        let reference = Ref {
            kind,
            name: name.to_string(),
            remote,
            oid: if peeled.is_empty() { oid } else { peeled }.to_string(),
            upstream: (!upstream.is_empty()).then(|| upstream.to_string()),
            ahead,
            behind,
            upstream_gone: gone,
            current: head == "*",
            time: time.trim().parse().unwrap_or(0),
            subject: subject.to_string(),
        };
        match kind {
            RefKind::Local => refs.local.push(reference),
            RefKind::Remote => refs.remote.push(reference),
            RefKind::Tag => refs.tags.push(reference),
        }
    }
    refs
}

/// "ahead 2, behind 1", "gone", "" → (ahead, behind, gone).
fn parse_track(track: &str) -> (u32, u32, bool) {
    let mut ahead = 0;
    let mut behind = 0;
    let mut gone = false;
    for part in track.split(',').map(str::trim) {
        if let Some(count) = part.strip_prefix("ahead ") {
            ahead = count.parse().unwrap_or(0);
        } else if let Some(count) = part.strip_prefix("behind ") {
            behind = count.parse().unwrap_or(0);
        } else if part == "gone" {
            gone = true;
        }
    }
    (ahead, behind, gone)
}

/// Local branches checked out recently, newest first: the targets of "checkout: moving from A to
/// B" in the HEAD reflog (git writes these messages in English whatever the locale).
fn recent_branches(repo: &Repo, local: &[Ref], current: Option<&str>) -> Vec<String> {
    let Ok(log) = repo
        .git()
        .read_only()
        .args(["reflog", "show", "--format=%gs", "-n", "300", "HEAD"])
        .output_string()
    else {
        return Vec::new();
    };
    let mut recent: Vec<String> = Vec::new();
    for line in log.lines() {
        let Some(moving) = line.strip_prefix("checkout: moving from ") else {
            continue;
        };
        // Branch names have no spaces: the first " to " separates the two.
        let Some((_, target)) = moving.split_once(" to ") else {
            continue;
        };
        let target = target.trim();
        if Some(target) == current
            || recent.iter().any(|name| name == target)
            || !local.iter().any(|branch| branch.name == target)
        {
            continue;
        }
        recent.push(target.to_string());
        if recent.len() == RECENT_LIMIT {
            break;
        }
    }
    recent
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Sandbox, commit_all, git, head, write};

    #[test]
    fn refs_list_branches_remotes_tags_and_recent_ones() {
        let sandbox = Sandbox::new();
        let (repo, remote) = sandbox.with_remote();
        let first = head(&repo);
        git(&repo, &["switch", "-q", "-c", "feature/x"]);
        write(&repo, "x.txt", "x\n");
        commit_all(&repo, "X");
        git(&repo, &["push", "-q", "-u", "origin", "feature/x"]);
        git(&repo, &["switch", "-q", "main"]);
        git(&repo, &["switch", "-q", "-c", "bugfix/y"]);
        git(&repo, &["switch", "-q", "main"]);
        write(&repo, "a.txt", "one\ntwo\nthree\nfour\n");
        let second = commit_all(&repo, "Four");
        git(&repo, &["tag", "v1", &first]);
        git(&repo, &["tag", "-a", "v2", "-m", "Release 2"]);
        // A teammate pushes to main, adds a branch and deletes feature/x.
        let other = sandbox.clone(&remote, "other");
        write(&other, "b.txt", "b\n");
        commit_all(&other, "B");
        git(&other, &["push", "-q", "origin", "main"]);
        git(&other, &["push", "-q", "origin", "main:remote-only"]);
        git(&other, &["push", "-q", "origin", "--delete", "feature/x"]);
        git(&repo, &["fetch", "-q", "--prune", "origin"]);
        git(&repo, &["remote", "set-head", "origin", "main"]);

        let refs = refs(&repo).unwrap();
        let names = |list: &[Ref]| list.iter().map(|r| r.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&refs.local), ["bugfix/y", "feature/x", "main"]);
        // The remote's HEAD is a symref: left out.
        assert_eq!(names(&refs.remote), ["origin/main", "origin/remote-only"]);
        assert_eq!(names(&refs.tags), ["v1", "v2"]);
        let main = refs.current().unwrap();
        assert_eq!(main.name, "main");
        assert_eq!(main.oid, second);
        assert_eq!(main.upstream.as_deref(), Some("origin/main"));
        assert_eq!((main.ahead, main.behind, main.upstream_gone), (1, 1, false));
        assert_eq!(main.subject, "Four");
        assert!(main.time > 0);
        let feature = refs.local("feature/x").unwrap();
        assert!(feature.upstream_gone);
        assert!(!feature.current);
        let remote_only = refs.remote("origin/remote-only").unwrap();
        assert_eq!(remote_only.remote.as_deref(), Some("origin"));
        assert_eq!(remote_only.short_name(), "remote-only");
        // Tags point at commits, the annotated one too.
        assert_eq!(refs.tags[0].oid, first);
        assert_eq!(refs.tags[1].oid, second);
        assert_eq!(refs.recent, ["bugfix/y", "feature/x"]);
        assert_eq!(refs.remotes, ["origin"]);
        assert_eq!(refs.name_of(&second), Some("main"));
    }

    #[test]
    fn a_fresh_repository_has_no_refs() {
        let sandbox = Sandbox::new();
        let repo = sandbox.repo("empty");
        let refs = refs(&repo).unwrap();
        assert!(refs.local.is_empty() && refs.recent.is_empty() && refs.remotes.is_empty());
    }
}
