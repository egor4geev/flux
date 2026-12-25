use crate::cli::GitError;
use crate::repo::Repo;
use crate::services::log::{LogCommit, LogFilter, parse_commit, records};

/// The fields of a commit for `--format`: a record starts with RS (`\x1e`), fields are separated by
/// US (`\x1f`) — none of them can contain those (`%s` is one line).
pub(in crate::services::log) const LOG_FORMAT: &str =
    "--format=%x1e%H%x1f%P%x1f%s%x1f%an%x1f%ae%x1f%at%x1f%cn%x1f%ct";

/// A page of the log: at most `limit` commits after the first `skip`.
pub fn log(
    repo: &Repo,
    filter: &LogFilter,
    skip: usize,
    limit: usize,
) -> Result<Vec<LogCommit>, GitError> {
    let revs = start_revs(repo, filter);
    let text = filter
        .text
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty());
    let mut command = log_command(repo, filter)
        .arg(format!("--skip={skip}"))
        .arg(format!("--max-count={limit}"));
    if let Some(text) = text {
        command = command.arg(format!("--grep={text}"));
    }
    let output = command
        .args(&revs)
        .arg("--")
        .args(&filter.paths)
        .output_string()?;
    let mut commits: Vec<LogCommit> = records(&output)
        .filter_map(|(header, _)| parse_commit(header))
        .collect();
    // A hash prefix: the commits it names are found whatever their message — on the first page,
    // and kept off the others.
    let by_hash = match text.filter(|text| looks_like_hash(text)) {
        Some(prefix) => commits_by_prefix(repo, filter, prefix)?,
        None => Vec::new(),
    };
    if !by_hash.is_empty() {
        commits.retain(|commit| !by_hash.iter().any(|found| found.oid == commit.oid));
        if skip == 0 {
            commits.splice(0..0, by_hash);
            commits.truncate(limit);
        }
    }
    Ok(commits)
}

/// `git log` with the format and the filters other than the text and the paths.
fn log_command(repo: &Repo, filter: &LogFilter) -> crate::cli::GitCommand {
    let mut command = repo.git().read_only().literal_pathspecs().args([
        "log",
        "--date-order",
        "--no-show-signature",
        "--no-color",
        LOG_FORMAT,
        // Authors and the text are plain words, not patterns, in any case.
        "--fixed-strings",
        "--regexp-ignore-case",
    ]);
    for author in filter
        .authors
        .iter()
        .filter(|author| !author.trim().is_empty())
    {
        command = command.arg(format!("--author={}", author.trim()));
    }
    if let Some(since) = filter.since {
        command = command.arg(format!("--since=@{since}"));
    }
    if let Some(until) = filter.until {
        command = command.arg(format!("--until=@{until}"));
    }
    command
}

/// The revisions the log starts from: the filter's, or every branch, remote branch and tag and
/// HEAD. HEAD is left out while its branch has no commits (git would fail on it); the others are
/// asked for even then — git has nothing to say of an empty repository, and says what is wrong
/// with one it can't read.
fn start_revs(repo: &Repo, filter: &LogFilter) -> Vec<String> {
    if !filter.revs.is_empty() {
        return filter.revs.clone();
    }
    let head = crate::ops::head_oid(repo).map(|_| "HEAD");
    ["--branches", "--remotes", "--tags"]
        .into_iter()
        .chain(head)
        .map(String::from)
        .collect()
}

fn looks_like_hash(text: &str) -> bool {
    (4..=40).contains(&text.len()) && text.chars().all(|c| c.is_ascii_hexdigit())
}

/// The commits whose hash starts with `prefix` that pass the filter's other conditions.
fn commits_by_prefix(
    repo: &Repo,
    filter: &LogFilter,
    prefix: &str,
) -> Result<Vec<LogCommit>, GitError> {
    // Every object with the prefix, then only commits among them.
    let Ok(objects) = repo
        .git()
        .read_only()
        .args([
            "rev-parse",
            &format!("--disambiguate={}", prefix.to_lowercase()),
        ])
        .output_string()
    else {
        return Ok(Vec::new());
    };
    if objects.trim().is_empty() {
        return Ok(Vec::new());
    }
    let types = repo
        .git()
        .read_only()
        .args(["cat-file", "--batch-check=%(objectname) %(objecttype)"])
        .stdin(objects)
        .output_string()?;
    let oids: Vec<&str> = types
        .lines()
        .filter_map(|line| line.strip_suffix(" commit"))
        .collect();
    if oids.is_empty() {
        return Ok(Vec::new());
    }
    let output = log_command(repo, filter)
        .arg("--no-walk")
        .args(&oids)
        .arg("--")
        .args(&filter.paths)
        .output_string()?;
    Ok(records(&output)
        .filter_map(|(header, _)| parse_commit(header))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::log::file_history;
    use crate::testing::{Sandbox, git, write};

    const T0: i64 = 1_700_000_000;

    fn commit_as(repo: &Repo, name: &str, email: &str, time: i64, message: &str) -> String {
        git(repo, &["add", "-A"]);
        // Seconds since the epoch must look like one to git (small numbers don't).
        let date = format!("@{} +0000", T0 + time);
        crate::cli::GitCommand::new(&repo.work_dir)
            .env("GIT_AUTHOR_NAME", name)
            .env("GIT_AUTHOR_EMAIL", email)
            .env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", &date)
            .args(["commit", "-q", "--allow-empty", "-m", message])
            .output()
            .unwrap();
        crate::testing::head(repo)
    }

    fn summaries(commits: &[LogCommit]) -> Vec<&str> {
        commits
            .iter()
            .map(|commit| commit.summary.as_str())
            .collect()
    }

    #[test]
    fn an_empty_repository_has_no_log() {
        let sandbox = Sandbox::new();
        let repo = sandbox.repo("r");
        assert!(log(&repo, &LogFilter::default(), 0, 10).unwrap().is_empty());
        assert!(file_history(&repo, "a.txt", 0, 10).unwrap().is_empty());
    }

    #[test]
    fn a_branch_without_commits_shows_the_others() {
        let sandbox = Sandbox::new();
        let repo = sandbox.repo("r");
        commit_as(&repo, "Alice", "alice@x.dev", 1_000, "Base commit");
        git(&repo, &["checkout", "-q", "--orphan", "fresh"]);
        let commits = log(&repo, &LogFilter::default(), 0, 10).unwrap();
        assert_eq!(summaries(&commits), ["Base commit"]);
    }

    #[test]
    fn a_repository_git_cannot_read_is_an_error() {
        let sandbox = Sandbox::new();
        let repo = sandbox.repo("r");
        commit_as(&repo, "Alice", "alice@x.dev", 1_000, "Base commit");
        std::fs::write(repo.common_dir.join("config"), "[[broken").unwrap();
        assert!(log(&repo, &LogFilter::default(), 0, 10).is_err());
    }

    #[test]
    fn the_log_shows_every_branch_and_filters() {
        let sandbox = Sandbox::new();
        let repo = sandbox.repo("r");
        write(&repo, "a.txt", "1\n");
        let base = commit_as(&repo, "Alice", "alice@x.dev", 1_000, "Base commit");
        git(&repo, &["checkout", "-q", "-b", "feature"]);
        write(&repo, "src/b.txt", "b\n");
        let feature = commit_as(&repo, "Bob", "bob@y.dev", 2_000, "Feature: add b");
        git(&repo, &["checkout", "-q", "main"]);
        write(&repo, "a.txt", "2\n");
        let fix = commit_as(&repo, "Alice", "alice@x.dev", 3_000, "Fix the bug");
        git(&repo, &["merge", "-q", "--no-edit", "feature"]);
        let merge = crate::testing::head(&repo);
        git(&repo, &["checkout", "-q", "-b", "other", &base]);
        let other = commit_as(&repo, "Carol", "carol@z.dev", 500, "Old other");
        git(&repo, &["checkout", "-q", "main"]);

        let all = log(&repo, &LogFilter::default(), 0, 100).unwrap();
        assert_eq!(all.len(), 5);
        assert_eq!(all[0].oid, merge);
        assert_eq!(all[0].parents, [fix.clone(), feature.clone()]);
        // A commit comes before its parents, whatever the dates.
        let position = |oid: &str| all.iter().position(|commit| commit.oid == oid).unwrap();
        assert!(position(&other) < position(&base));
        assert_eq!(all.last().unwrap().oid, base);
        assert_eq!(all[position(&feature)].author, "Bob");
        assert_eq!(all[position(&feature)].author_email, "bob@y.dev");
        assert_eq!(all[position(&feature)].author_time, T0 + 2_000);

        // Pages.
        let first = log(&repo, &LogFilter::default(), 0, 2).unwrap();
        let second = log(&repo, &LogFilter::default(), 2, 2).unwrap();
        let rest = log(&repo, &LogFilter::default(), 4, 2).unwrap();
        let paged: Vec<LogCommit> = first.into_iter().chain(second).chain(rest).collect();
        assert_eq!(paged, all);

        let only = |filter: LogFilter| {
            let commits = log(&repo, &filter, 0, 100).unwrap();
            summaries(&commits)
                .into_iter()
                .map(str::to_string)
                .collect::<Vec<_>>()
        };
        // A branch.
        assert_eq!(
            only(LogFilter {
                revs: vec!["other".into()],
                ..Default::default()
            }),
            ["Old other", "Base commit"]
        );
        // Authors: any of them, by a part of the name or e-mail, in any case.
        assert_eq!(
            only(LogFilter {
                authors: vec!["BOB".into(), "carol@".into()],
                ..Default::default()
            }),
            ["Feature: add b", "Old other"]
        );
        // Dates.
        assert_eq!(
            only(LogFilter {
                since: Some(T0 + 1_500),
                until: Some(T0 + 2_500),
                ..Default::default()
            }),
            ["Feature: add b"]
        );
        // A path: a directory.
        assert_eq!(
            only(LogFilter {
                paths: vec!["src".into()],
                ..Default::default()
            }),
            ["Feature: add b"]
        );
        // Text: a part of the message, not a pattern; with an author.
        assert_eq!(
            only(LogFilter {
                text: Some("fix THE".into()),
                ..Default::default()
            }),
            ["Fix the bug"]
        );
        assert_eq!(
            only(LogFilter {
                text: Some("feature: add".into()),
                authors: vec!["alice".into()],
                ..Default::default()
            }),
            Vec::<String>::new()
        );
        assert_eq!(
            only(LogFilter {
                text: Some("b.*".into()),
                ..Default::default()
            }),
            Vec::<String>::new()
        );
        // A hash prefix.
        assert_eq!(
            only(LogFilter {
                text: Some(feature[..7].to_uppercase()),
                ..Default::default()
            }),
            ["Feature: add b"]
        );
        let by_hash = LogFilter {
            text: Some(fix[..10].to_string()),
            ..Default::default()
        };
        assert_eq!(only(by_hash.clone()), ["Fix the bug"]);
        assert!(log(&repo, &by_hash, 1, 10).unwrap().is_empty());
    }
}
