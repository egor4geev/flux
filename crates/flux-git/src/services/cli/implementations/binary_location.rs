use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The git binary: the first `git` on `PATH`, otherwise the usual places (an app started from the
/// Finder gets a short `PATH`). `None` — git isn't installed.
pub fn git_binary() -> Option<&'static Path> {
    static BINARY: OnceLock<Option<PathBuf>> = OnceLock::new();
    BINARY
        .get_or_init(|| {
            if cfg!(windows) {
                return windows_git();
            }
            let from_path = std::env::var_os("PATH")
                .into_iter()
                .flat_map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
                .map(|dir| dir.join("git"));
            let known = [
                "/opt/homebrew/bin/git",
                "/usr/local/bin/git",
                "/usr/bin/git",
            ]
            .into_iter()
            .map(PathBuf::from);
            find_git_in(
                from_path.chain(known),
                flux_platform::process::is_macos_dev_tool_stub,
            )
        })
        .as_deref()
}

fn find_git_in(
    candidates: impl IntoIterator<Item = PathBuf>,
    is_stub: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    candidates
        .into_iter()
        .find(|path| path.is_file() && !is_stub(path))
}

/// Windows: `git.exe` on the `PATH` (by `PATHEXT`), otherwise in Git for Windows' own folder
/// (`Git\cmd\git.exe` under Program Files or `%LOCALAPPDATA%\Programs`): its installer may leave
/// the `PATH` alone.
fn windows_git() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    flux_platform::process::find_in_path("git", &path).or_else(|| {
        flux_platform::process::program_dirs()
            .into_iter()
            .map(|dir| dir.join("Git").join("cmd").join("git.exe"))
            .find(|git| git.is_file())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_stub_git_when_developer_tools_are_missing() {
        let dir = std::env::temp_dir().join(format!("flux-git-stub-{}", std::process::id()));
        let stub_dir = dir.join("usr-bin");
        let brew_dir = dir.join("brew-bin");
        std::fs::create_dir_all(&stub_dir).unwrap();
        std::fs::create_dir_all(&brew_dir).unwrap();
        let stub_git = stub_dir.join("git");
        let brew_git = brew_dir.join("git");
        std::fs::write(&stub_git, "").unwrap();
        std::fs::write(&brew_git, "").unwrap();

        let no_tools =
            |p: &Path| flux_platform::process::is_dev_tool_stub_in(p, &stub_dir, || false);
        assert_eq!(find_git_in([stub_git.clone()], no_tools), None);
        assert_eq!(
            find_git_in([stub_git.clone(), brew_git.clone()], no_tools),
            Some(brew_git)
        );
        let with_tools =
            |p: &Path| flux_platform::process::is_dev_tool_stub_in(p, &stub_dir, || true);
        assert_eq!(find_git_in([stub_git.clone()], with_tools), Some(stub_git));

        std::fs::remove_dir_all(&dir).ok();
    }
}
