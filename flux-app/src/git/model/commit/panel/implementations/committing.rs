//! What a commit asks of each repository: the files it takes, whole or partly.

use std::path::PathBuf;

use flux_git::{CommitContent, CommitFile, CommitRequest};

use crate::git::model::commit::panel::Included;

/// The request of each repository the commit takes (`partial` — the contents of partly checked
/// files); a merge in progress gets one even without files. Runs in the commit's task, before the
/// store commits.
pub(in crate::git) fn commit_requests(
    included: &[Included],
    partial: &[(PathBuf, String)],
    merging: Vec<usize>,
    message: String,
    amend: bool,
) -> Vec<(usize, CommitRequest)> {
    let mut requests: Vec<(usize, CommitRequest)> = Vec::new();
    for item in included {
        let change = &item.change;
        let mut files = vec![CommitFile {
            path: change.relative.clone(),
            content: match partial.iter().find(|(path, _)| *path == change.path) {
                Some((_, content)) => CommitContent::Partial(content.clone().into_bytes()),
                None => CommitContent::WorkTree,
            },
        }];
        if let Some(orig) = &item.orig_relative {
            files.push(CommitFile {
                path: orig.clone(),
                content: CommitContent::WorkTree,
            });
        }
        match requests.iter_mut().find(|(repo, _)| *repo == change.repo) {
            Some((_, request)) => request.files.extend(files),
            None => requests.push((
                change.repo,
                CommitRequest {
                    message: message.clone(),
                    amend,
                    files,
                    author: None,
                },
            )),
        }
    }
    // A merge in progress is concluded by its commit even when its result is HEAD's tree.
    for repo in merging {
        if !requests.iter().any(|(at, _)| *at == repo) {
            requests.push((
                repo,
                CommitRequest {
                    message: message.clone(),
                    amend: false,
                    files: Vec::new(),
                    author: None,
                },
            ));
        }
    }
    requests
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::Change;
    use flux_git::FileStatus;

    fn included(repo: usize, relative: &str, orig_relative: Option<&str>) -> Included {
        Included {
            change: Change {
                repo,
                path: PathBuf::from(format!("/r{repo}/{relative}")),
                relative: relative.into(),
                orig_path: None,
                status: FileStatus::Modified,
                conflict: None,
            },
            partial: false,
            orig_relative: orig_relative.map(Into::into),
        }
    }

    #[test]
    fn a_commit_asks_each_repository_once_and_concludes_a_merge() {
        let items = vec![
            included(0, "a.rs", None),
            included(0, "new.rs", Some("old.rs")),
            included(1, "b.rs", None),
        ];
        let partial = vec![(PathBuf::from("/r0/a.rs"), "part".to_string())];
        let requests = commit_requests(&items, &partial, vec![1, 2], "Fix".into(), true);
        let repos: Vec<usize> = requests.iter().map(|(repo, _)| *repo).collect();
        assert_eq!(repos, vec![0, 1, 2]);
        let files = &requests[0].1.files;
        assert_eq!(files.len(), 3);
        assert!(matches!(&files[0].content, CommitContent::Partial(bytes) if bytes == b"part"));
        assert_eq!(files[2].path, "old.rs");
        assert!(matches!(files[2].content, CommitContent::WorkTree));
        assert!(requests[0].1.amend && requests[1].1.amend);
        // A merge without checked files gets an empty request of its own, never amended.
        assert!(requests[2].1.files.is_empty() && !requests[2].1.amend);
        assert_eq!(requests[2].1.message, "Fix");
    }
}
