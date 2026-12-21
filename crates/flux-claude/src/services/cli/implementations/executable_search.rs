//! Where `claude` may be: the `PATH`, the installers' folders, nvm's Node versions.

use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Where the Windows installers put `claude`, besides the `PATH`: the native installer's
/// `%USERPROFILE%\.local\bin\claude.exe`, npm's `%APPDATA%\npm\claude.cmd`, Bun's
/// `%USERPROFILE%\.bun\bin\claude.exe`.
pub fn windows_install_paths(home: Option<&Path>, app_data: Option<&Path>) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(home) = home {
        paths.push(home.join(".local").join("bin").join("claude.exe"));
    }
    if let Some(app_data) = app_data {
        paths.push(app_data.join("npm").join("claude.cmd"));
    }
    if let Some(home) = home {
        paths.push(home.join(".bun").join("bin").join("claude.exe"));
    }
    paths
}

/// Where to look for `claude`: the `PATH`, then where the native installer, Homebrew, npm and nvm
/// put it. On Windows the `PATH` and the installers' folders of [`windows_install_paths`].
pub(in crate::services::cli) fn search_path() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = env::var_os("PATH")
        .map(|path| env::split_paths(&path).collect())
        .unwrap_or_default();
    if cfg!(windows) {
        let app_data = env::var_os("APPDATA").map(PathBuf::from);
        let installers =
            windows_install_paths(flux_platform::paths::home().as_deref(), app_data.as_deref());
        for dir in installers.iter().filter_map(|path| path.parent()) {
            if !dirs
                .iter()
                .any(|known| flux_platform::same_path(known, dir))
            {
                dirs.push(dir.to_path_buf());
            }
        }
        return dirs;
    }
    if let Some(home) = flux_platform::paths::home() {
        dirs.push(home.join(".local/bin"));
        dirs.push(home.join(".claude/local"));
        dirs.push(home.join(".npm-global/bin"));
        dirs.push(home.join(".bun/bin"));
        dirs.extend(nvm_bins(&home.join(".nvm/versions/node")));
    }
    dirs.extend(
        ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"]
            .into_iter()
            .map(PathBuf::from),
    );
    let mut unique = Vec::new();
    for dir in dirs {
        if !unique.contains(&dir) {
            unique.push(dir);
        }
    }
    unique
}

/// The search path as a `PATH` value for the CLI: the commands Claude runs (git, cargo, node) are
/// found as in the user's terminal.
pub(in crate::services::cli) fn search_path_env() -> OsString {
    env::join_paths(search_path().into_iter().filter(|dir| dir.is_dir())).unwrap_or_default()
}

/// `bin` directories of the Node versions installed by nvm, newest first.
fn nvm_bins(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut versions: Vec<(Vec<u32>, PathBuf)> = entries
        .filter_map(Result::ok)
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let version = name
                .trim_start_matches('v')
                .split('.')
                .map(|part| part.parse().unwrap_or(0))
                .collect();
            (version, entry.path().join("bin"))
        })
        .collect();
    versions.sort_by(|a, b| b.0.cmp(&a.0));
    versions.into_iter().map(|(_, bin)| bin).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::cli::git_bash_in;

    #[test]
    fn windows_installs_and_git_bash() {
        let home = Path::new(r"C:\Users\me");
        let app_data = Path::new(r"C:\Users\me\AppData\Roaming");
        let paths = windows_install_paths(Some(home), Some(app_data));
        let shown: Vec<String> = paths
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        let separator = std::path::MAIN_SEPARATOR;
        assert_eq!(
            shown[0],
            format!(r"C:\Users\me{separator}.local{separator}bin{separator}claude.exe")
        );
        assert_eq!(
            shown[1],
            format!(r"C:\Users\me\AppData\Roaming{separator}npm{separator}claude.cmd")
        );
        assert!(windows_install_paths(None, None).is_empty());

        let program_files = PathBuf::from(r"C:\Program Files");
        let bash = program_files.join("Git").join("bin").join("bash.exe");
        let only = |file: PathBuf| move |path: &Path| path == file;
        // Git's own folder, found without git on the PATH.
        assert_eq!(
            git_bash_in(
                None,
                None,
                std::slice::from_ref(&program_files),
                only(bash.clone())
            ),
            Some(bash.clone())
        );
        // Next to the git on the PATH, as the CLI looks.
        let scoop = Path::new("D:").join("scoop").join("git");
        let git = scoop.join("cmd").join("git.exe");
        let scoop_bash = scoop.join("bin").join("bash.exe");
        assert_eq!(
            git_bash_in(None, Some(&git), &[], only(scoop_bash.clone())),
            Some(scoop_bash)
        );
        // The user's variable first; a missing file is passed over.
        let custom = Path::new("E:").join("bash.exe");
        assert_eq!(
            git_bash_in(Some(&custom), None, &[], only(custom.clone())),
            Some(custom.clone())
        );
        assert_eq!(
            git_bash_in(Some(&custom), None, &[program_files], only(bash.clone())),
            Some(bash)
        );
        assert_eq!(git_bash_in(None, None, &[], |_| true), None);
    }
}
