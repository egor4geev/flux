use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// In every project (a README): chosen even when nothing on the Mac points at it.
pub(in crate::welcome::ui::languages) const EVERYWHERE: &[&str] = &["flux.markdown"];

/// The programs that tell a language is used on this Mac, by its plugin.
const TOOLCHAINS: &[(&str, &[&str])] = &[
    ("flux.rust", &["cargo", "rustc", "rustup"]),
    ("flux.go", &["go"]),
    ("flux.cpp", &["cmake", "ninja", "meson"]),
    (
        "flux.python",
        &["python3", "python", "uv", "poetry", "pyenv"],
    ),
    ("flux.dockerfile", &["docker", "podman"]),
    ("flux.sql", &["psql", "mysql", "pg_ctl"]),
    ("flux.yaml", &["kubectl", "helm"]),
    ("flux.json", &["node", "npm", "deno", "bun"]),
];

/// What comes along with a found language: `Cargo.toml` is TOML, a Compose file is YAML.
const ALONG: &[(&str, &str)] = &[("flux.rust", "flux.toml"), ("flux.dockerfile", "flux.yaml")];

/// Folders whose programs say nothing about the user: macOS's own (its `python3` only offers to
/// install the developer tools, `make` and `sqlite3` are always there) and the developer tools'.
const SYSTEM_DIRS: &[&str] = &["/usr/bin", "/bin", "/usr/sbin", "/sbin"];

const SYSTEM_PREFIXES: &[&str] = &["/System/", "/Library/Developer/", "/Applications/Xcode"];

/// The usual homes of toolchains, looked in besides the PATH (`~` is the home folder).
const HOMES: &[&str] = &[
    "~/.cargo/bin",
    "~/.local/bin",
    "~/.pyenv/shims",
    "~/.pyenv/bin",
    "~/.bun/bin",
    "~/.deno/bin",
    "~/.volta/bin",
    "~/.docker/bin",
    "/usr/local/go/bin",
    "/opt/homebrew/bin",
    "/usr/local/bin",
    "/Applications/Docker.app/Contents/Resources/bin",
];

/// The folders to look for toolchains in: the login shell's PATH and the usual homes, without
/// macOS's own folders and the developer tools'.
pub(in crate::welcome::ui::languages) fn search_dirs(path: &str, home: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let homes = HOMES.iter().map(|dir| match dir.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(dir),
    });
    for dir in path
        .split(':')
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .chain(homes)
    {
        let text = dir.to_string_lossy();
        let system = SYSTEM_DIRS
            .iter()
            .any(|system| text.trim_end_matches('/') == *system)
            || SYSTEM_PREFIXES
                .iter()
                .any(|prefix| text.starts_with(prefix));
        if !system && !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs
}

/// The plugins whose toolchains are in `dirs` (`is_program` — an executable file is there).
pub(in crate::welcome::ui::languages) fn found_on_this_mac(
    dirs: &[PathBuf],
    is_program: impl Fn(&Path) -> bool,
) -> HashSet<String> {
    TOOLCHAINS
        .iter()
        .filter(|(_, programs)| {
            programs.iter().any(|program| {
                dirs.iter().any(|dir| {
                    flux_platform::process::program_files(dir, program)
                        .iter()
                        .any(|file| is_program(file))
                })
            })
        })
        .map(|(plugin, _)| plugin.to_string())
        .collect()
}

/// The choice before the user touches it: the found languages, what comes along with them, and
/// what every project has.
pub(in crate::welcome::ui::languages) fn preselected(found: &HashSet<String>) -> BTreeSet<String> {
    let mut chosen: BTreeSet<String> = found.iter().cloned().collect();
    for (with, along) in ALONG {
        if found.contains(*with) {
            chosen.insert(along.to_string());
        }
    }
    chosen.extend(EVERYWHERE.iter().map(|id| id.to_string()));
    chosen
}

/// An executable file (a link to one counts: Homebrew's programs are links).
pub(in crate::welcome::ui::languages) fn is_program(path: &Path) -> bool {
    flux_platform::process::is_executable(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::welcome::ui::languages::ORDER;

    #[test]
    fn macos_own_folders_say_nothing() {
        let home = Path::new("/Users/someone");
        let dirs = search_dirs(
            "/usr/bin:/opt/homebrew/bin:/bin:/Library/Developer/CommandLineTools/usr/bin:/usr/bin/",
            home,
        );
        assert!(
            !dirs
                .iter()
                .any(|dir| dir.starts_with("/usr/bin") || dir == Path::new("/bin"))
        );
        assert!(!dirs.iter().any(|dir| dir.starts_with("/Library/Developer")));
        // The usual homes are looked in too, once each.
        assert!(dirs.contains(&home.join(".cargo/bin")));
        assert_eq!(
            dirs.iter()
                .filter(|dir| *dir == Path::new("/opt/homebrew/bin"))
                .count(),
            1
        );
    }

    #[cfg(unix)]
    #[test]
    fn toolchains_found_on_disk_choose_their_languages() {
        let root = std::env::temp_dir().join(format!("flux-welcome-langs-{}", std::process::id()));
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let program = |name: &str, executable: bool| {
            use std::os::unix::fs::PermissionsExt;
            let path = bin.join(name);
            std::fs::write(&path, "#!/bin/sh\n").unwrap();
            let mode = if executable { 0o755 } else { 0o644 };
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        program("cargo", true);
        program("docker", true);
        // A file that can't run isn't a program.
        program("go", false);
        let found = found_on_this_mac(std::slice::from_ref(&bin), is_program);
        assert_eq!(
            found,
            HashSet::from(["flux.rust".to_string(), "flux.dockerfile".to_string()])
        );
        let chosen = preselected(&found);
        // Cargo.toml and Compose files come along; Markdown is in every project.
        for id in [
            "flux.rust",
            "flux.toml",
            "flux.dockerfile",
            "flux.yaml",
            "flux.markdown",
        ] {
            assert!(chosen.contains(id), "{id} isn't chosen");
        }
        assert!(!chosen.contains("flux.go"));
        assert!(!chosen.contains("flux.cpp"));
        // CMake / Ninja / Meson select C · C++; Apple's clang alone does not.
        program("clang", true);
        assert!(!found_on_this_mac(std::slice::from_ref(&bin), is_program).contains("flux.cpp"));
        program("cmake", true);
        assert!(found_on_this_mac(std::slice::from_ref(&bin), is_program).contains("flux.cpp"));
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn every_toolchain_names_a_language_of_the_order() {
        for (plugin, _) in TOOLCHAINS {
            assert!(ORDER.contains(plugin), "{plugin} isn't in ORDER");
        }
        for (with, along) in ALONG {
            assert!(ORDER.contains(with) && ORDER.contains(along));
        }
    }
}
