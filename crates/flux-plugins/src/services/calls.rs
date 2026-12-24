//! Git state and file diffs, diagnostic conversion and background file reads for plugin calls.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use flux_core::Rope;
use flux_git::{FileStatus, GitError, Repo, RepoState};
use flux_plugin::api::diagnostics::{
    Diagnostic as ApiDiagnostic, FileDiagnostics, Severity as ApiSeverity,
};
use flux_plugin::api::git::{Change as ApiChange, ChangeKind, Repository};
use flux_plugin::api::types::Range as ApiRange;

use crate::editor::diagnostics::{Diagnostic, Problem, Severity};
use crate::git::GitStore;
use crate::{path_text, to_offset, to_position};

/// Open or reveal a file in the plugin's data folder or one the user granted to it.
pub fn open_file(plugin: &str, path: &str, reveal: bool, cx: &mut gpui::App) {
    let path = std::path::Path::new(path);
    if crate::images::allowed(plugin, path, cx) {
        match reveal {
            true => crate::conversation::reveal_path(path, cx),
            false => crate::conversation::open_with_system(path, cx),
        }
    } else {
        log::warn!(
            "plugin {plugin}: {} is neither in its data folder nor given to it, not opened",
            path.display()
        );
    }
}

/// A diff larger than this isn't given to a plugin.
const MAX_DIFF_BYTES: usize = 16 << 20;
/// A file whose problems a server published, larger than this, isn't read to turn the server's
/// positions into characters (its positions are passed as they are).
const MAX_READ_BYTES: u64 = 8 << 20;

/// `git.repositories`: every repository of the project.
pub fn repositories(git: &GitStore) -> Vec<Repository> {
    git.repos()
        .iter()
        .map(|entry| Repository {
            root: path_text(&entry.repo.work_dir),
            branch: entry.status.branch.head.clone(),
            head: entry.status.branch.oid.clone(),
            operation: operation_name(entry.operation.state).map(Into::into),
        })
        .collect()
}

/// The name of an operation in progress, as the API gives it.
fn operation_name(state: RepoState) -> Option<&'static str> {
    match state {
        RepoState::Normal => None,
        RepoState::Merging => Some("merge"),
        RepoState::Rebasing => Some("rebase"),
        RepoState::CherryPicking => Some("cherry-pick"),
        RepoState::Reverting => Some("revert"),
        RepoState::Bisecting => Some("bisect"),
    }
}

/// `git.status`: the changed files of every repository.
pub fn changes(git: &GitStore) -> Vec<ApiChange> {
    git.changes()
        .into_iter()
        .map(|change| ApiChange {
            path: path_text(&change.path),
            old_path: change.orig_path.as_deref().map(path_text),
            kind: change_kind(change.status),
        })
        .collect()
}

fn change_kind(status: FileStatus) -> ChangeKind {
    match status {
        FileStatus::Modified | FileStatus::TypeChanged => ChangeKind::Modified,
        FileStatus::Added => ChangeKind::Added,
        FileStatus::Deleted => ChangeKind::Deleted,
        FileStatus::Renamed => ChangeKind::Renamed,
        FileStatus::Untracked => ChangeKind::Untracked,
        FileStatus::Conflicted => ChangeKind::Conflicted,
    }
}

/// What the plugins hear of the repositories, as a number: the roots, the branches, HEADs,
/// operations and changed files. `git-changed` comes when it changes — the store notifies of much
/// more (progress, branches read, the commit's checkboxes).
pub fn git_state(git: &GitStore) -> u64 {
    let mut hasher = DefaultHasher::new();
    for entry in git.repos() {
        entry.repo.work_dir.hash(&mut hasher);
        entry.status.branch.head.hash(&mut hasher);
        entry.status.branch.oid.hash(&mut hasher);
        operation_name(entry.operation.state).hash(&mut hasher);
        for change in &entry.status.entries {
            change.path.hash(&mut hasher);
            change.orig_path.hash(&mut hasher);
            change.status.hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// A file's changes against HEAD as a unified diff (`git diff HEAD -- <file>`, the file as it is
/// on disk); a file HEAD doesn't have — untracked, or no commit yet — all of it as new.
pub fn file_diff(repo: &Repo, path: &Path, untracked: bool) -> Result<String, String> {
    let relative = repo
        .relative(path)
        .ok_or_else(|| format!("{} isn't in the repository", path.display()))?;
    if !untracked {
        let diff = repo
            .git()
            .read_only()
            .literal_pathspecs()
            .args(["diff", "--no-ext-diff", "HEAD", "--", relative.as_str()])
            .output();
        match diff {
            Ok(bytes) => return limited(bytes),
            Err(err) if !no_head(&err) => return Err(err.to_string()),
            Err(_) => {}
        }
    }
    if !path.is_file() {
        return Ok(String::new());
    }
    let output = repo
        .git()
        .read_only()
        .args([
            "diff",
            "--no-ext-diff",
            "--no-index",
            "--",
            "/dev/null",
            relative.as_str(),
        ])
        .run_unchecked(None, |_| {})
        .map_err(|err| err.to_string())?;
    // `--no-index` exits with 1 when the files differ: that's the diff.
    if !output.success && output.stdout.is_empty() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    limited(output.stdout)
}

/// The repository has no commit yet: `HEAD` names nothing.
fn no_head(err: &GitError) -> bool {
    let text = err.to_string();
    text.contains("HEAD")
        && ["unknown revision", "bad revision", "ambiguous argument"]
            .iter()
            .any(|known| text.contains(known))
}

fn limited(bytes: Vec<u8>) -> Result<String, String> {
    if bytes.len() > MAX_DIFF_BYTES {
        return Err(format!(
            "The diff is larger than {} MB",
            MAX_DIFF_BYTES >> 20
        ));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

// --- Problems ---

/// Read published files, merge and order diagnostics in the window call's background task.
pub fn collect_diagnostics(
    ready: Vec<FileDiagnostics>,
    published: Vec<(PathBuf, Vec<flux_lsp::lsp_types::Diagnostic>)>,
    plugins: Vec<(PathBuf, Vec<ApiDiagnostic>)>,
) -> Vec<FileDiagnostics> {
    let mut files = ready;
    for (file, diagnostics) in published {
        let text = std::fs::metadata(&file)
            .ok()
            .filter(|meta| meta.len() <= MAX_READ_BYTES)
            .and_then(|_| std::fs::read_to_string(&file).ok())
            .map(|text| Rope::from_str(&text));
        let diagnostics = match &text {
            Some(text) => crate::editor::diagnostics::from_lsp(text, &diagnostics)
                .iter()
                .map(|diagnostic| from_editor(text, diagnostic))
                .collect(),
            None => diagnostics.iter().map(from_lsp_as_sent).collect(),
        };
        merge(&mut files, &file, diagnostics);
    }
    for (file, diagnostics) in plugins {
        merge(&mut files, &file, diagnostics);
    }
    for file in &mut files {
        file.diagnostics.sort_by_key(|diagnostic| {
            (
                diagnostic.range.start.line,
                diagnostic.range.start.column,
                severity_rank(diagnostic.severity),
            )
        });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
}

/// Adds a file's problems to the list: to its entry, if it has one.
fn merge(files: &mut Vec<FileDiagnostics>, file: &Path, diagnostics: Vec<ApiDiagnostic>) {
    if diagnostics.is_empty() {
        return;
    }
    let path = path_text(file);
    match files.iter_mut().find(|known| known.path == path) {
        Some(known) => known.diagnostics.extend(diagnostics),
        None => files.push(FileDiagnostics { path, diagnostics }),
    }
}

fn severity_rank(severity: ApiSeverity) -> u8 {
    match severity {
        ApiSeverity::Error => 0,
        ApiSeverity::Warning => 1,
        ApiSeverity::Info => 2,
        ApiSeverity::Hint => 3,
    }
}

fn api_severity(severity: Severity) -> ApiSeverity {
    match severity {
        Severity::Error => ApiSeverity::Error,
        Severity::Warning => ApiSeverity::Warning,
        Severity::Info => ApiSeverity::Info,
        Severity::Hint => ApiSeverity::Hint,
    }
}

fn severity(severity: ApiSeverity) -> Severity {
    match severity {
        ApiSeverity::Error => Severity::Error,
        ApiSeverity::Warning => Severity::Warning,
        ApiSeverity::Info => Severity::Info,
        ApiSeverity::Hint => Severity::Hint,
    }
}

/// A document's problem as the API gives it: positions in lines and characters of `text`.
pub fn from_editor(text: &Rope, diagnostic: &Diagnostic) -> ApiDiagnostic {
    ApiDiagnostic {
        range: ApiRange {
            start: to_position(text, diagnostic.range.start),
            end: to_position(text, diagnostic.range.end),
        },
        severity: api_severity(diagnostic.severity),
        message: diagnostic.message.clone(),
        source: diagnostic.source.clone(),
        code: diagnostic.code.clone(),
    }
}

/// A server's problem of a file that couldn't be read: its positions as the server sent them.
fn from_lsp_as_sent(diagnostic: &flux_lsp::lsp_types::Diagnostic) -> ApiDiagnostic {
    let position = |position: flux_lsp::lsp_types::Position| flux_plugin::api::types::Position {
        line: position.line,
        column: position.character,
    };
    ApiDiagnostic {
        range: ApiRange {
            start: position(diagnostic.range.start),
            end: position(diagnostic.range.end),
        },
        severity: api_severity(crate::editor::diagnostics::severity_from_lsp(diagnostic)),
        message: diagnostic.message.clone(),
        source: diagnostic.source.clone(),
        code: crate::editor::diagnostics::code_from_lsp(diagnostic),
    }
}

/// A plugin's problem of a file no document shows, as the Problems panel lists it; without a
/// source — `source` (the plugin's name).
pub fn to_problem(diagnostic: &ApiDiagnostic, source: &str) -> Problem {
    let source = diagnostic
        .source
        .as_deref()
        .filter(|source| !source.trim().is_empty())
        .unwrap_or(source);
    Problem {
        line: diagnostic.range.start.line as usize + 1,
        column: diagnostic.range.start.column as usize + 1,
        severity: severity(diagnostic.severity),
        message: diagnostic.message.trim().to_string(),
        origin: Some(match &diagnostic.code {
            Some(code) => format!("{source} {code}"),
            None => source.to_string(),
        }),
    }
}

/// A plugin's problems → the document's, positions in `text` (clamped to it; a backwards range
/// is turned around); without a source — `source` (the plugin's name). The owner is set by
/// [`crate::editor::diagnostics::Diagnostics::set`].
pub fn to_editor_diagnostics(
    text: &Rope,
    published: &[ApiDiagnostic],
    source: &str,
) -> Vec<Diagnostic> {
    published
        .iter()
        .map(|diagnostic| {
            let start = to_offset(text, &diagnostic.range.start);
            let end = to_offset(text, &diagnostic.range.end);
            Diagnostic {
                range: start.min(end)..start.max(end),
                severity: severity(diagnostic.severity),
                message: diagnostic.message.clone(),
                source: Some(
                    diagnostic
                        .source
                        .clone()
                        .filter(|source| !source.trim().is_empty())
                        .unwrap_or_else(|| source.to_string()),
                ),
                code: diagnostic.code.clone(),
                owner: 0,
                pulled: false,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_plugin::api::types::Position;

    fn at(line: u32, column: u32) -> Position {
        Position { line, column }
    }

    fn problem(start: Position, end: Position, source: Option<&str>) -> ApiDiagnostic {
        ApiDiagnostic {
            range: ApiRange { start, end },
            severity: ApiSeverity::Warning,
            message: "unused".into(),
            source: source.map(Into::into),
            code: Some("W1".into()),
        }
    }

    #[test]
    fn statuses_become_change_kinds() {
        assert_eq!(change_kind(FileStatus::Modified), ChangeKind::Modified);
        assert_eq!(change_kind(FileStatus::TypeChanged), ChangeKind::Modified);
        assert_eq!(change_kind(FileStatus::Added), ChangeKind::Added);
        assert_eq!(change_kind(FileStatus::Deleted), ChangeKind::Deleted);
        assert_eq!(change_kind(FileStatus::Renamed), ChangeKind::Renamed);
        assert_eq!(change_kind(FileStatus::Untracked), ChangeKind::Untracked);
        assert_eq!(change_kind(FileStatus::Conflicted), ChangeKind::Conflicted);
        assert_eq!(operation_name(RepoState::Normal), None);
        assert_eq!(
            operation_name(RepoState::CherryPicking),
            Some("cherry-pick")
        );
    }

    #[test]
    fn published_problems_land_on_characters_of_the_text() {
        // "é" and "🦀" are one character each (two and four bytes, the crab is two UTF-16 units).
        let text = Rope::from_str("fn é() {}\nlet 🦀 = 1;\n");
        let items = to_editor_diagnostics(
            &text,
            &[
                problem(at(1, 4), at(1, 5), None),
                // Backwards, and past the end of its line: turned around and clamped.
                problem(at(0, 40), at(0, 3), Some("lint")),
                // Past the last line: the end of the text.
                problem(at(9, 0), at(9, 0), Some("  ")),
            ],
            "Linter",
        );
        assert_eq!(text.slice(items[0].range.clone()).to_string(), "🦀");
        assert_eq!(text.slice(items[1].range.clone()).to_string(), "é() {}");
        assert_eq!(items[0].source.as_deref(), Some("Linter"));
        assert_eq!(items[1].source.as_deref(), Some("lint"));
        assert_eq!(
            items[2].source.as_deref(),
            Some("Linter"),
            "a blank source is none"
        );
        assert_eq!(items[2].range, text.len_chars()..text.len_chars());
        assert_eq!(items[0].severity, Severity::Warning);
        assert_eq!(items[0].code.as_deref(), Some("W1"));
        // And back: the same lines and columns.
        let back = from_editor(&text, &items[0]);
        assert_eq!(back.range.start, at(1, 4));
        assert_eq!(back.range.end, at(1, 5));
        assert_eq!(back.severity, ApiSeverity::Warning);
    }

    #[test]
    fn server_positions_are_kept_when_the_file_cant_be_read() {
        use flux_lsp::lsp_types::{self, DiagnosticSeverity};
        let diagnostic = lsp_types::Diagnostic {
            range: lsp_types::Range::new(
                lsp_types::Position::new(2, 6),
                lsp_types::Position::new(2, 9),
            ),
            severity: Some(DiagnosticSeverity::ERROR),
            message: "mismatched types".into(),
            source: Some("rustc".into()),
            code: Some(lsp_types::NumberOrString::String("E0308".into())),
            ..Default::default()
        };
        let item = from_lsp_as_sent(&diagnostic);
        assert_eq!(item.range.start, at(2, 6));
        assert_eq!(item.range.end, at(2, 9));
        assert_eq!(item.severity, ApiSeverity::Error);
        assert_eq!(item.code.as_deref(), Some("E0308"));
        assert_eq!(item.source.as_deref(), Some("rustc"));
    }

    #[test]
    fn files_merge_their_problems() {
        let mut files = Vec::new();
        merge(
            &mut files,
            Path::new("/p/a.rs"),
            vec![problem(at(0, 0), at(0, 1), None)],
        );
        merge(&mut files, Path::new("/p/b.rs"), Vec::new());
        merge(
            &mut files,
            Path::new("/p/a.rs"),
            vec![problem(at(1, 0), at(1, 1), None)],
        );
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].diagnostics.len(), 2);
    }

    #[test]
    fn background_diagnostics_merge_and_sort_files_and_positions() {
        let ready = vec![FileDiagnostics {
            path: "b.rs".into(),
            diagnostics: vec![problem(at(2, 0), at(2, 1), None)],
        }];
        let plugins = vec![
            (
                PathBuf::from("b.rs"),
                vec![problem(at(0, 3), at(0, 4), None)],
            ),
            (
                PathBuf::from("a.rs"),
                vec![problem(at(1, 0), at(1, 1), None)],
            ),
        ];
        let files = collect_diagnostics(ready, Vec::new(), plugins);
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].path, "a.rs");
        assert_eq!(files[1].path, "b.rs");
        assert_eq!(files[1].diagnostics[0].range.start, at(0, 3));
        assert_eq!(files[1].diagnostics[1].range.start, at(2, 0));
    }

    #[test]
    fn a_diff_against_head_and_of_a_new_file() {
        let dir =
            std::env::temp_dir().join(format!("flux-plugin-calls-diff-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let status = std::process::Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(args)
                .output()
                .unwrap();
            assert!(status.status.success(), "git {args:?}");
        };
        git(&["init", "-q"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        let repo = Repo::discover(&dir).unwrap();
        let file = repo.work_dir.join("a.txt");
        // No commit yet: the whole file is new.
        let diff = file_diff(&repo, &file, false).unwrap();
        assert!(diff.contains("+one"), "{diff}");
        git(&["add", "a.txt"]);
        git(&["commit", "-q", "-m", "first"]);
        assert_eq!(file_diff(&repo, &file, false).unwrap(), "");
        std::fs::write(&file, "one\ntwo\n").unwrap();
        let diff = file_diff(&repo, &file, false).unwrap();
        assert!(diff.contains("+two") && diff.contains("a/a.txt"), "{diff}");
        let new = repo.work_dir.join("b.txt");
        std::fs::write(&new, "fresh\n").unwrap();
        let diff = file_diff(&repo, &new, true).unwrap();
        assert!(
            diff.contains("+fresh") && diff.contains("new file"),
            "{diff}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
