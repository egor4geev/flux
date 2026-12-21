use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use flux_agent::FileDiff;

use crate::services::worktree::{Snapshot, git_output, parse_name_status, text};

/// How long all of a snapshot's git calls together may take (a huge untracked folder): past it
/// the command simply isn't tracked.
const GIT_BUDGET: Duration = Duration::from_secs(8);

/// Changed files listed at most: a command that rewrote a whole tree isn't a reviewable edit.
const MAX_FILES: usize = 200;

static NEXT: AtomicU64 = AtomicU64::new(1);

impl Snapshot {
    /// Records the files of the git project `cwd` belongs to; `None` outside git or when git
    /// fails or takes too long.
    pub fn take(cwd: &Path) -> Option<Self> {
        let deadline = Instant::now() + GIT_BUDGET;
        let paths = git_output(
            cwd,
            &[
                "rev-parse",
                "--path-format=absolute",
                "--show-toplevel",
                "--git-common-dir",
                "--git-path",
                "index",
            ],
            &[],
            deadline,
        )?;
        let paths = String::from_utf8(paths).ok()?;
        let mut lines = paths.lines();
        let (root, common, index) = (lines.next()?, lines.next()?, lines.next()?);
        let scratch = std::env::temp_dir().join(format!(
            "flux-codex-snapshot-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut snapshot = Self {
            root: PathBuf::from(root),
            objects: PathBuf::from(common).join("objects"),
            scratch,
            tree: String::new(),
        };
        std::fs::create_dir_all(snapshot.scratch.join("objects")).ok()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ =
                std::fs::set_permissions(&snapshot.scratch, std::fs::Permissions::from_mode(0o700));
        }
        // Starting from the repository's index lets git skip hashing files that didn't change.
        let _ = std::fs::copy(index, snapshot.scratch.join("index"));
        snapshot.tree = snapshot.write_tree(deadline)?;
        Some(snapshot)
    }

    /// The files that differ from the snapshot now: their text before (`None` — the file is
    /// new) and after (empty — it was deleted). Binary and very large files are left out: they
    /// can't be put back from text.
    pub fn changes(&self) -> Vec<FileDiff> {
        let deadline = Instant::now() + GIT_BUDGET;
        let Some(tree) = self.write_tree(deadline) else {
            return Vec::new();
        };
        if tree == self.tree {
            return Vec::new();
        }
        let Some(listed) = self.git(
            &[
                "diff-tree",
                "-r",
                "-z",
                "--no-renames",
                "--name-status",
                &self.tree,
                &tree,
            ],
            deadline,
        ) else {
            return Vec::new();
        };
        let mut diffs = Vec::new();
        for (status, path) in parse_name_status(&listed).into_iter().take(MAX_FILES) {
            let old_text = match status {
                'A' => None,
                _ => match self
                    .git(
                        &["cat-file", "blob", &format!("{}:{path}", self.tree)],
                        deadline,
                    )
                    .and_then(text)
                {
                    Some(old) => Some(old),
                    None => continue,
                },
            };
            let file = self.root.join(&path);
            let new_text = match status {
                'D' => String::new(),
                _ => match std::fs::read(&file).ok().and_then(text) {
                    Some(new) => new,
                    None => continue,
                },
            };
            diffs.push(FileDiff {
                path: file,
                old_text,
                new_text,
            });
        }
        diffs
    }

    /// Stages every file into the scratch index and writes its tree.
    fn write_tree(&self, deadline: Instant) -> Option<String> {
        self.git(&["add", "-A", "--ignore-errors", "."], deadline)?;
        let tree = self.git(&["write-tree"], deadline)?;
        let tree = String::from_utf8(tree).ok()?.trim().to_string();
        (!tree.is_empty()).then_some(tree)
    }

    fn git(&self, args: &[&str], deadline: Instant) -> Option<Vec<u8>> {
        let objects = self.scratch.join("objects");
        let index = self.scratch.join("index");
        git_output(
            &self.root,
            args,
            &[
                ("GIT_INDEX_FILE", index.as_os_str()),
                ("GIT_OBJECT_DIRECTORY", objects.as_os_str()),
                ("GIT_ALTERNATE_OBJECT_DIRECTORIES", self.objects.as_os_str()),
            ],
            deadline,
        )
    }
}

impl Drop for Snapshot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.scratch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    fn git(dir: &Path, args: &[&str]) {
        // No background maintenance after the commit: its lock file in `.git/objects` would
        // throw the count of the repository's objects off.
        let status = Command::new("git")
            .args(["-c", "maintenance.auto=false", "-c", "gc.auto=0"])
            .args(args)
            .current_dir(dir)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.com")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.com")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    fn repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "-q"]);
        std::fs::write(dir.path().join("counter.txt"), "value = 10\n").unwrap();
        std::fs::write(dir.path().join("old.txt"), "old\n").unwrap();
        std::fs::write(dir.path().join(".gitignore"), "ignored.txt\n").unwrap();
        git(dir.path(), &["add", "-A"]);
        git(dir.path(), &["commit", "-qm", "init"]);
        // Uncommitted work the command must not be blamed for, and must be known before.
        std::fs::write(dir.path().join("draft.txt"), "draft\n").unwrap();
        dir
    }

    /// Loose objects and packs of the repository; lock files and `info/` don't count.
    fn objects_count(dir: &Path) -> usize {
        let objects = dir.join(".git").join("objects");
        let loose: usize = std::fs::read_dir(&objects)
            .map(|entries| {
                entries
                    .flatten()
                    .filter(|entry| {
                        let name = entry.file_name();
                        let name = name.to_string_lossy();
                        name.len() == 2 && name.chars().all(|c| c.is_ascii_hexdigit())
                    })
                    .map(|entry| std::fs::read_dir(entry.path()).map_or(0, |files| files.count()))
                    .sum()
            })
            .unwrap_or(0);
        let packs = std::fs::read_dir(objects.join("pack")).map_or(0, |files| files.count());
        loose + packs
    }

    #[test]
    fn a_command_s_edits_come_back_as_file_diffs() {
        let dir = repo();
        let before_objects = objects_count(dir.path());
        let snapshot = Snapshot::take(&dir.path().join(".")).unwrap();

        // What an approved `printf … >> counter.txt; rm old.txt; …` does.
        std::fs::write(dir.path().join("counter.txt"), "value = 10\nvalue = 20\n").unwrap();
        std::fs::remove_file(dir.path().join("old.txt")).unwrap();
        std::fs::write(dir.path().join("new.txt"), "new\n").unwrap();
        std::fs::write(dir.path().join("ignored.txt"), "ignored\n").unwrap();

        let mut diffs = snapshot.changes();
        diffs.sort_by(|a, b| a.path.cmp(&b.path));
        let root = PathBuf::from(
            String::from_utf8(
                Command::new("git")
                    .args(["rev-parse", "--show-toplevel"])
                    .current_dir(dir.path())
                    .output()
                    .unwrap()
                    .stdout,
            )
            .unwrap()
            .trim(),
        );
        assert_eq!(
            diffs,
            vec![
                FileDiff {
                    path: root.join("counter.txt"),
                    old_text: Some("value = 10\n".into()),
                    new_text: "value = 10\nvalue = 20\n".into(),
                },
                FileDiff {
                    path: root.join("new.txt"),
                    old_text: None,
                    new_text: "new\n".into(),
                },
                FileDiff {
                    path: root.join("old.txt"),
                    old_text: Some("old\n".into()),
                    new_text: String::new(),
                },
            ]
        );
        // The project's repository got nothing: the scratch objects go with the snapshot.
        assert_eq!(objects_count(dir.path()), before_objects);
        let scratch = snapshot.scratch.clone();
        drop(snapshot);
        assert!(!scratch.exists());
    }

    #[test]
    fn nothing_changed_and_no_repository_mean_no_diffs() {
        let dir = repo();
        let snapshot = Snapshot::take(dir.path()).unwrap();
        assert!(snapshot.changes().is_empty());

        let plain = tempfile::tempdir().unwrap();
        assert!(Snapshot::take(plain.path()).is_none());
    }
}
