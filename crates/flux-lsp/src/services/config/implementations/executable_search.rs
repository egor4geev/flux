use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{env, fs};

/// Where servers and the tools they run (`cargo`, `go`, `node`) are looked for: `PATH` first, then
/// the usual install locations that a GUI app's minimal `PATH` lacks — cargo and rustup, Homebrew,
/// Go, user-local bins (pipx), Node managers (Volta, nvm — newest version first), MacPorts, and
/// macOS's `/etc/paths` and `/etc/paths.d`. Also passed to servers as their `PATH`.
pub fn search_path() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(path) = env::var_os("PATH") {
        dirs.extend(env::split_paths(&path));
    }
    let home = flux_platform::paths::home();
    let in_home = |relative: &str| home.as_ref().map(|home| home.join(relative));

    if let Some(cargo_home) = env::var_os("CARGO_HOME") {
        dirs.push(PathBuf::from(cargo_home).join("bin"));
    }
    dirs.extend(in_home(".cargo/bin"));
    // Homebrew's rustup is keg-only: its proxies (cargo, rust-analyzer) are not linked into bin.
    dirs.push("/opt/homebrew/opt/rustup/bin".into());
    dirs.push("/usr/local/opt/rustup/bin".into());
    dirs.push("/opt/homebrew/bin".into());
    dirs.push("/opt/homebrew/sbin".into());
    dirs.push("/usr/local/bin".into());

    if let Some(gobin) = env::var_os("GOBIN") {
        dirs.push(gobin.into());
    }
    if let Some(gopath) = env::var_os("GOPATH") {
        dirs.extend(env::split_paths(&gopath).map(|dir| dir.join("bin")));
    }
    dirs.extend(in_home("go/bin"));
    dirs.extend(in_home(".local/bin"));

    // npm's global packages on Windows (`npm install -g` puts `.cmd` files there).
    if cfg!(windows) {
        dirs.extend(env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("npm")));
    }
    dirs.extend(in_home(".volta/bin"));
    dirs.extend(in_home(".npm-global/bin"));
    dirs.extend(in_home(".bun/bin"));
    if let Some(nvm) = in_home(".nvm/versions/node") {
        dirs.extend(nvm_versions(&nvm));
    }
    dirs.push("/opt/local/bin".into());
    dirs.extend(system_paths());

    let mut unique = Vec::with_capacity(dirs.len());
    for dir in dirs {
        if !dir.as_os_str().is_empty() && !unique.contains(&dir) {
            unique.push(dir);
        }
    }
    unique
}

/// [`search_path`] as a `PATH` value: only the directories that exist.
pub(crate) fn search_path_env() -> OsString {
    let dirs = search_path().into_iter().filter(|dir| dir.is_dir());
    env::join_paths(dirs).unwrap_or_default()
}

/// `bin` directories of the Node versions installed by nvm, newest first.
fn nvm_versions(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(root) else {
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

/// `/etc/paths` and the files in `/etc/paths.d`: what macOS's `path_helper` adds to a login
/// shell's `PATH`.
fn system_paths() -> Vec<PathBuf> {
    let mut files = vec![PathBuf::from("/etc/paths")];
    if let Ok(entries) = fs::read_dir("/etc/paths.d") {
        let mut more: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
        more.sort();
        files.extend(more);
    }
    files
        .iter()
        .filter_map(|file| fs::read_to_string(file).ok())
        .flat_map(|contents| {
            contents
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .map(PathBuf::from)
                .collect::<Vec<_>>()
        })
        .collect()
}

pub(in crate::services::config) fn is_executable(path: &Path) -> bool {
    flux_platform::process::is_executable(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_path_keeps_path_first_and_has_no_duplicates() {
        let dirs = search_path();
        if let Some(path) = env::var_os("PATH")
            && let Some(first) = env::split_paths(&path).find(|d| !d.as_os_str().is_empty())
        {
            assert_eq!(dirs[0], first);
        }
        for (i, dir) in dirs.iter().enumerate() {
            assert!(!dirs[..i].contains(dir), "{dir:?} twice");
        }
        assert!(dirs.contains(&PathBuf::from("/opt/homebrew/bin")));
    }

    #[test]
    fn nvm_versions_newest_first() {
        let root = tempfile::tempdir().unwrap();
        for version in ["v18.19.0", "v20.11.1", "v9.0.0", "v20.2.0"] {
            fs::create_dir_all(root.path().join(version).join("bin")).unwrap();
        }
        let bins: Vec<String> = nvm_versions(root.path())
            .iter()
            .map(|bin| {
                let version = bin.parent().unwrap().file_name().unwrap();
                version.to_string_lossy().into_owned()
            })
            .collect();
        assert_eq!(bins, ["v20.11.1", "v20.2.0", "v18.19.0", "v9.0.0"]);
    }
}
