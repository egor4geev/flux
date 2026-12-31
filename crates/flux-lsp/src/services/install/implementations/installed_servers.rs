use std::fs;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use serde_json::Value;

use crate::config::{Install, ServerConfig};
use crate::services::install::{
    NodePaths, Source, WINDOWS, entry_in, is_executable, is_there, npm_command, program_name,
};

/// Tools that servers run, installed by Flux next to them; added to every server's `PATH`.
const TOOLS: &[&str] = &["shellcheck"];

static DIR: RwLock<Option<PathBuf>> = RwLock::new(None);

/// Where installed servers live (`~/Library/Application Support/flux/servers`); set by the app at
/// start. Without it nothing is installed or found there.
pub fn set_dir(dir: PathBuf) {
    if let Ok(mut current) = DIR.write() {
        *current = Some(dir);
    }
}

/// The folder of [`set_dir`].
pub fn dir() -> Option<PathBuf> {
    DIR.read().ok()?.clone()
}

/// Where the server comes from now: the machine first, as [`ServerConfig::resolve_command`] does.
pub fn source(config: &ServerConfig) -> Source {
    if let Some(path) = config.resolve_system_command() {
        return Source::System(path);
    }
    match dir().and_then(|dir| installed_home(&dir, config)) {
        Some((home, _)) => Source::Flux {
            version: installed_version(&home, config),
        },
        None => Source::Missing,
    }
}

/// From the `install.json` of the server's folder: `version`, or for an npm server — the version of
/// its package.
fn installed_version(home: &Path, config: &ServerConfig) -> Option<String> {
    let manifest = fs::read_to_string(home.join("install.json")).ok()?;
    let manifest: Value = serde_json::from_str(&manifest).ok()?;
    let version = match (&manifest["version"], &config.install) {
        (Value::String(version), _) => version.as_str(),
        (_, Some(Install::Npm { packages, .. })) => {
            manifest["packages"][package_name(packages.first()?)].as_str()?
        }
        _ => return None,
    };
    Some(version.trim_start_matches('v').to_string())
}

/// The command of a server Flux installed, if it is there (an npm server also needs Flux's
/// Node.js).
pub(crate) fn installed_command(config: &ServerConfig) -> Option<PathBuf> {
    installed_in(&dir()?, config)
}

/// The folder Flux installed the server in (`servers/<name>`, or the folder of another server
/// installed from the same packages), if it is installed: what [`crate::config::SERVER_DIR`] means.
pub(crate) fn installed_dir(config: &ServerConfig) -> Option<PathBuf> {
    installed_home(&dir()?, config).map(|(home, _)| home)
}

/// The command, if `<dir>/<name>` has the server installed by the same recipe: when a new Flux
/// changes the recipe (another package version, another source), the old install is replaced.
pub(in crate::services::install) fn installed_in(
    dir: &Path,
    config: &ServerConfig,
) -> Option<PathBuf> {
    installed_home(dir, config).map(|(_, command)| command)
}

/// Where the server is installed (its folder) and its command. An npm server may live in the folder
/// of another server installed from the same packages: the JSON, HTML and CSS servers all come from
/// `vscode-langservers-extracted`, and one copy (~90 MB) serves the three.
fn installed_home(dir: &Path, config: &ServerConfig) -> Option<(PathBuf, PathBuf)> {
    let recipe = config.install.as_ref()?;
    let node_ready = !matches!(recipe, Install::Npm { .. })
        || is_executable(&NodePaths::of(&dir.join("node"), WINDOWS).node);
    if !node_ready {
        return None;
    }
    let recipe_of = |home: &Path| -> Option<String> {
        let manifest = fs::read_to_string(home.join("install.json")).ok()?;
        let manifest: Value = serde_json::from_str(&manifest).ok()?;
        manifest["recipe"].as_str().map(str::to_string)
    };
    let home = dir.join(&config.name);
    if matches!(recipe, Install::PyPi { .. }) {
        let command = entry_in(dir, &config.name, recipe, None)?;
        let folder = command.strip_prefix(dir).ok()?.components().next()?;
        return Some((dir.join(folder), command));
    }
    let path = command_path(dir, &config.name, recipe);
    if is_there(recipe, &path) && recipe_of(&home).as_deref() == Some(recipe_key(recipe).as_str()) {
        return Some((home, path));
    }
    let Install::Npm { packages, bin } = recipe else {
        return None;
    };
    let same_packages = format!("npm:{}:", packages.join(","));
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|other| other.is_dir() && *other != home)
        .find_map(|other| {
            let command = npm_command(&other, bin, WINDOWS);
            let shared = recipe_of(&other).is_some_and(|key| key.starts_with(&same_packages));
            (shared && is_executable(&command)).then_some((other, command))
        })
}

/// What an install was made from, kept in its `install.json`.
pub(in crate::services::install) fn recipe_key(recipe: &Install) -> String {
    match recipe {
        Install::Npm { packages, bin } => format!("npm:{}:{bin}", packages.join(",")),
        Install::GitHubRelease { repo, asset, bin } => format!("github:{repo}:{asset}:{bin}"),
        Install::GitHubArchive {
            repo,
            assets,
            entry,
        } => format!("archive:{repo}:{assets:?}:{entry}"),
        Install::PyPi { package, entry } => format!("pypi:{package}:{entry}"),
        Install::GoInstall { package, bin } => format!("go:{package}:{bin}"),
        Install::Rustup { fallback, .. } => recipe_key(fallback),
    }
}

/// The package name of an npm spec: `typescript@6` → `typescript`, `@scope/x@1` → `@scope/x`.
pub(in crate::services::install) fn package_name(spec: &str) -> &str {
    match spec.rfind('@') {
        Some(at) if at > 0 => &spec[..at],
        _ => spec,
    }
}

/// Where `recipe` puts the server's executable under `dir`.
pub(in crate::services::install) fn command_path(
    dir: &Path,
    name: &str,
    recipe: &Install,
) -> PathBuf {
    let home = dir.join(name);
    match recipe {
        Install::Npm { bin, .. } => npm_command(&home, bin, WINDOWS),
        Install::GitHubRelease { bin, .. } | Install::GoInstall { bin, .. } => {
            home.join("bin").join(program_name(bin, WINDOWS))
        }
        Install::GitHubArchive { entry, .. } | Install::PyPi { entry, .. } => {
            recipe_entry(&home, entry)
        }
        Install::Rustup { fallback, .. } => command_path(dir, name, fallback),
    }
}

/// The entry of an unpacked archive; on Windows a program is written in the recipe without its
/// `.exe`, one recipe for every system.
pub(in crate::services::install) fn recipe_entry(home: &Path, entry: &str) -> PathBuf {
    let path = home.join(entry);
    let program = home.join(format!("{entry}.exe"));
    match WINDOWS && !path.exists() && program.is_file() {
        true => program,
        false => path,
    }
}

/// Flux's Node.js `bin`, if `program` is an npm server Flux installed: it must run first in the
/// server's `PATH` (the scripts start with `#!/usr/bin/env node`).
pub(crate) fn node_bin_for(config: &ServerConfig, program: &Path) -> Option<PathBuf> {
    let dir = dir()?;
    if !matches!(config.install, Some(Install::Npm { .. })) || !program.starts_with(&dir) {
        return None;
    }
    Some(NodePaths::of(&dir.join("node"), WINDOWS).bin)
}

/// `bin` directories of the tools Flux installed for servers.
pub(crate) fn tool_dirs() -> Vec<PathBuf> {
    let Some(dir) = dir() else {
        return Vec::new();
    };
    TOOLS
        .iter()
        .map(|tool| dir.join(tool).join("bin"))
        .filter(|bin| bin.is_dir())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::install::{config, make_executable, write_manifest};
    use serde_json::json;

    #[test]
    fn npm_package_names_and_recipe_changes() {
        assert_eq!(package_name("typescript@6"), "typescript");
        assert_eq!(package_name("typescript"), "typescript");
        assert_eq!(package_name("@scope/pkg@1.2"), "@scope/pkg");
        assert_eq!(package_name("@scope/pkg"), "@scope/pkg");

        // An install made by another recipe doesn't count: a new Flux replaces it.
        let dir = tempfile::tempdir().unwrap();
        let tool = |asset: &str| {
            config(
                "tool",
                Install::GitHubRelease {
                    repo: "acme/tool".into(),
                    asset: asset.into(),
                    bin: "tool".into(),
                },
            )
        };
        let old = tool("tool-1.gz");
        let bin = dir
            .path()
            .join("tool")
            .join("bin")
            .join(program_name("tool", WINDOWS));
        fs::create_dir_all(bin.parent().unwrap()).unwrap();
        fs::write(&bin, "").unwrap();
        make_executable(&bin).unwrap();
        assert_eq!(installed_in(dir.path(), &old), None, "no manifest");
        write_manifest(
            &dir.path().join("tool"),
            json!({ "recipe": recipe_key(old.install.as_ref().unwrap()) }),
        )
        .unwrap();
        assert_eq!(installed_in(dir.path(), &old), Some(bin));
        assert_eq!(installed_in(dir.path(), &tool("tool-2.gz")), None);
    }

    #[test]
    fn npm_servers_of_the_same_packages_share_an_install() {
        let dir = tempfile::tempdir().unwrap();
        let node = NodePaths::of(&dir.path().join("node"), WINDOWS).node;
        fs::create_dir_all(node.parent().unwrap()).unwrap();
        fs::write(&node, "").unwrap();
        make_executable(&node).unwrap();
        let server = |name: &str, bin: &str| {
            config(
                name,
                Install::Npm {
                    packages: vec!["vscode-langservers-extracted".into()],
                    bin: bin.into(),
                },
            )
        };
        let json = server("vscode-json-language-server", "vscode-json-language-server");
        let html = server("vscode-html-language-server", "vscode-html-language-server");
        let home = dir.path().join("vscode-json-language-server");
        for bin in ["vscode-json-language-server", "vscode-html-language-server"] {
            let path = npm_command(&home, bin, WINDOWS);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "").unwrap();
            make_executable(&path).unwrap();
        }
        assert_eq!(installed_in(dir.path(), &html), None, "no manifest yet");
        write_manifest(
            &home,
            json!({
                "recipe": recipe_key(json.install.as_ref().unwrap()),
                "packages": { "vscode-langservers-extracted": "4.10.0" },
            }),
        )
        .unwrap();
        assert_eq!(
            installed_in(dir.path(), &html),
            Some(npm_command(&home, "vscode-html-language-server", WINDOWS))
        );
        assert_eq!(
            installed_version(&installed_home(dir.path(), &html).unwrap().0, &html).as_deref(),
            Some("4.10.0")
        );
        // Another package set doesn't count.
        let other = config(
            "x-server",
            Install::Npm {
                packages: vec!["other".into()],
                bin: "vscode-html-language-server".into(),
            },
        );
        assert_eq!(installed_in(dir.path(), &other), None);
    }

    #[test]
    fn install_layout() {
        let dir = Path::new("/servers");
        let npm = Install::Npm {
            packages: vec!["pyright".into()],
            bin: "pyright-langserver".into(),
        };
        // On Windows npm's `.cmd` and the `.exe`.
        let (npm_bin, exe) = if WINDOWS {
            ("pyright-langserver.cmd", "rust-analyzer.exe")
        } else {
            ("pyright-langserver", "rust-analyzer")
        };
        assert_eq!(
            command_path(dir, "pyright", &npm),
            Path::new("/servers/pyright/node_modules/.bin").join(npm_bin)
        );
        let rustup = Install::Rustup {
            component: "rust-analyzer".into(),
            fallback: Box::new(Install::GitHubRelease {
                repo: "rust-lang/rust-analyzer".into(),
                asset: "x".into(),
                bin: "rust-analyzer".into(),
            }),
        };
        assert_eq!(
            command_path(dir, "rust-analyzer", &rustup),
            Path::new("/servers/rust-analyzer/bin").join(exe)
        );
    }
}
