use std::path::Path;

use crate::cli::GitCommand;
use crate::repo::Repo;

/// A local repository's path as a remote's URL. A canonical Windows path (`\\?\C:\…`) has a `:`
/// and no `/` before it: git would take it for an ssh host; the plain `C:\…` is a path.
pub(crate) fn url(path: &Path) -> String {
    let path = path.to_str().unwrap();
    path.strip_prefix(r"\\?\").unwrap_or(path).to_string()
}

pub(in crate::services::testing) fn configure(path: &Path) {
    for (key, value) in [
        ("user.name", "Flux Test"),
        ("user.email", "test@flux.dev"),
        ("commit.gpgsign", "false"),
        ("tag.gpgsign", "false"),
        ("rerere.enabled", "false"),
        ("pull.rebase", "false"),
        ("merge.conflictStyle", "merge"),
        // Git for Windows checks files out with `\r\n` by default.
        ("core.autocrlf", "false"),
    ] {
        run(path, &["config", key, value]);
    }
}

pub(in crate::services::testing) fn run(dir: &Path, args: &[&str]) -> String {
    GitCommand::new(dir)
        .args(args)
        .output_string()
        .unwrap_or_else(|err| panic!("git {args:?}: {err} {:?}", err.details()))
}

/// Runs git in the repository; panics on failure.
pub(crate) fn git(repo: &Repo, args: &[&str]) -> String {
    run(&repo.work_dir, args)
}
