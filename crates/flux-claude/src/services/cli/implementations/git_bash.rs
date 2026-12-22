//! The Git Bash the Claude CLI needs on Windows, and the terminal variable that names it.

use std::env;
use std::path::{Path, PathBuf};

/// The variable that tells the Claude CLI on Windows where Git Bash is.
pub const GIT_BASH_VARIABLE: &str = "CLAUDE_CODE_GIT_BASH_PATH";

/// The Git Bash the Claude CLI runs its commands in on Windows (it doesn't start without one):
/// see [`git_bash_in`]. `None` elsewhere and when Git for Windows isn't installed.
pub fn git_bash() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let configured = env::var_os(GIT_BASH_VARIABLE).map(PathBuf::from);
    let path = env::var_os("PATH").unwrap_or_default();
    let git = flux_platform::process::find_in_path("git", &path);
    let program_dirs = flux_platform::process::program_dirs();
    git_bash_in(
        configured.as_deref(),
        git.as_deref(),
        &program_dirs,
        |file| file.is_file(),
    )
}

/// What a terminal that runs `claude` adds to its environment: on Windows where Git Bash is (as
/// [`Cli::command`] tells the CLI), elsewhere nothing.
///
/// [`Cli::command`]: crate::Cli::command
pub fn terminal_env() -> Vec<(String, String)> {
    git_bash()
        .map(|bash| {
            (
                GIT_BASH_VARIABLE.to_string(),
                bash.to_string_lossy().into_owned(),
            )
        })
        .into_iter()
        .collect()
}

/// Where Git Bash is: `configured` (`CLAUDE_CODE_GIT_BASH_PATH`) when the file is there; else
/// `bin\bash.exe` two folders above `git` (`…\Git\cmd\git.exe` → `…\Git\bin\bash.exe`, as the
/// CLI looks); else `Git\bin\bash.exe` in one of `program_dirs` (Program Files, the per-user
/// `%LOCALAPPDATA%\Programs`). `exists` says which files are there.
pub fn git_bash_in(
    configured: Option<&Path>,
    git: Option<&Path>,
    program_dirs: &[PathBuf],
    exists: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let next_to_git = git
        .and_then(|git| git.parent()?.parent())
        .map(|dir| dir.join("bin").join("bash.exe"));
    let installed = program_dirs
        .iter()
        .map(|dir| dir.join("Git").join("bin").join("bash.exe"));
    configured
        .map(Path::to_path_buf)
        .into_iter()
        .chain(next_to_git)
        .chain(installed)
        .find(|bash| exists(bash))
}
