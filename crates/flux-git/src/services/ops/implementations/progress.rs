use std::fs;
use std::path::Path;

use crate::repo::Repo;
use crate::services::ops::Operation;
use crate::status::{RepoState, repo_state};

/// Reads the operation in progress: only files, no git process — cheap enough for every status.
pub fn operation(repo: &Repo) -> Operation {
    let dir = &repo.git_dir;
    let state = repo_state(dir);
    let mut op = Operation {
        state,
        ..Default::default()
    };
    let read = |name: &str| read_trimmed(&dir.join(name));
    match state {
        RepoState::Merging => {
            op.incoming = read("MERGE_HEAD").and_then(|heads| heads.lines().next().map(Into::into));
        }
        RepoState::CherryPicking => op.incoming = read("CHERRY_PICK_HEAD"),
        RepoState::Reverting => op.incoming = read("REVERT_HEAD"),
        RepoState::Rebasing => {
            let base = if dir.join("rebase-merge").is_dir() {
                "rebase-merge"
            } else {
                "rebase-apply"
            };
            let file = |name: &str| read(&format!("{base}/{name}"));
            op.rebase_branch = file("head-name")
                .filter(|name| name != "detached HEAD")
                .map(|name| name.trim_start_matches("refs/heads/").to_string());
            op.rebase_onto = file("onto");
            op.stopped_at = file("stopped-sha").or_else(|| file("original-commit"));
            let number = |name: &str| file(name).and_then(|value| value.parse::<u32>().ok());
            op.step = match base {
                "rebase-merge" => {
                    commit_steps(&dir.join(base)).or_else(|| number("msgnum").zip(number("end")))
                }
                _ => number("next").zip(number("last")),
            };
        }
        RepoState::Normal | RepoState::Bisecting => {}
    }
    if matches!(
        state,
        RepoState::Merging | RepoState::CherryPicking | RepoState::Reverting
    ) && let Some(message) = read("MERGE_MSG")
    {
        let message: Vec<&str> = message
            .lines()
            .filter(|line| !line.starts_with('#'))
            .collect();
        let message = message.join("\n").trim().to_string();
        if state == RepoState::Merging {
            op.incoming_name = merged_name(&message);
        }
        op.message = (!message.is_empty()).then_some(message);
    }
    op
}

/// The step of an interactive rebase counted in commits: the `exec` lines Flux adds (new messages)
/// are no steps for the user. From the `done` and `git-rebase-todo` lists of `rebase-merge`.
fn commit_steps(dir: &Path) -> Option<(u32, u32)> {
    let count = |name: &str| -> Option<u32> {
        let text = fs::read_to_string(dir.join(name)).ok()?;
        Some(
            text.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .filter(|line| {
                    let command = line.split_whitespace().next().unwrap_or("");
                    !matches!(
                        command,
                        "exec" | "x" | "break" | "b" | "label" | "l" | "reset" | "t"
                    )
                })
                .count() as u32,
        )
    };
    let done = count("done")?;
    let todo = count("git-rebase-todo").unwrap_or(0);
    (done > 0).then_some((done, done + todo))
}

/// "Merge branch 'feature/x'", "Merge remote-tracking branch 'origin/main' into dev" →
/// "feature/x", "origin/main".
fn merged_name(message: &str) -> Option<String> {
    let first = message.lines().next()?;
    let start = first.find('\'')? + 1;
    let end = start + first[start..].find('\'')?;
    Some(first[start..end].to_string())
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merged_names_come_from_the_message() {
        assert_eq!(
            merged_name("Merge branch 'feature/x'").as_deref(),
            Some("feature/x")
        );
        assert_eq!(
            merged_name("Merge remote-tracking branch 'origin/main' into dev\n\nbody").as_deref(),
            Some("origin/main")
        );
        assert_eq!(merged_name("Merge commit"), None);
    }
}
