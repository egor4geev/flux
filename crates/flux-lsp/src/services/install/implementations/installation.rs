use std::sync::atomic::AtomicBool;
use std::{fs, io};

use crate::config::{Install, ServerConfig};
use crate::services::install::{
    Installer, Progress, Sources, WINDOWS, dir, find_python, find_tool, github_arch, node_platform,
    system, windows_asset,
};

/// `check` messages, short enough for the status bar; the app may translate them.
pub const NEEDS_GO: &str = "Needs Go";

pub const UNSUPPORTED: &str = "Can't be installed on this system";

pub const NO_INSTALLER: &str = "Flux can't install it";

/// A package of PyPI needs a Python to run it.
pub const NEEDS_PYTHON: &str = "Needs Python";

/// A download had no connection, or lost it.
pub const OFFLINE: &str = "No connection. Check the network and try again";

/// The app hasn't said where to install ([`set_dir`]).
///
/// [`set_dir`]: crate::services::install::set_dir
pub(in crate::services::install) const NO_DIRECTORY: &str = "No directory for language servers";

/// `install` was canceled.
pub const CANCELED: &str = "Installation canceled";

/// Whether Flux can install this server here: `Err` with a reason for the user ([`NEEDS_GO`],
/// [`UNSUPPORTED`], [`NO_INSTALLER`]) when it can't. Needs no network: whether the download works
/// shows only when installing.
pub fn check(config: &ServerConfig) -> Result<(), String> {
    match &config.install {
        Some(recipe) => check_recipe(recipe),
        None => Err(NO_INSTALLER.into()),
    }
}

pub(in crate::services::install) fn check_recipe(recipe: &Install) -> Result<(), String> {
    match recipe {
        Install::Npm { .. } => node_platform().map(|_| ()).ok_or(UNSUPPORTED.into()),
        Install::GitHubRelease { asset, .. } => {
            let system = cfg!(target_os = "macos") || (WINDOWS && windows_asset(asset).is_some());
            let supported = system && github_arch().is_some();
            supported.then_some(()).ok_or(UNSUPPORTED.into())
        }
        Install::GitHubArchive { assets, .. } => {
            let supported = assets.contains_key(system()) || assets.contains_key("any");
            supported.then_some(()).ok_or(UNSUPPORTED.into())
        }
        Install::PyPi { .. } => find_python().map(|_| ()).ok_or(NEEDS_PYTHON.into()),
        Install::GoInstall { .. } => find_tool("go").map(|_| ()).ok_or(NEEDS_GO.into()),
        Install::Rustup { fallback, .. } => match find_tool("rustup") {
            Some(_) => Ok(()),
            None => check_recipe(fallback),
        },
    }
}

/// Installs the server; afterwards [`ServerConfig::resolve_command`] finds it. Installs of the same
/// server from other windows or Flux processes wait for each other instead of racing. `cancel`
/// stops it between steps. `Err` — a message for the status bar.
pub fn install(
    config: &ServerConfig,
    progress: &(dyn Fn(Progress) + Sync),
    cancel: &AtomicBool,
) -> Result<(), String> {
    check(config)?;
    if config.resolve_command().is_some() {
        return Ok(());
    }
    let dir = dir().ok_or(NO_DIRECTORY)?;
    Installer {
        dir,
        sources: Sources::default(),
        progress,
        cancel,
    }
    .install_with(config, false)
}

/// Installs the latest version again, even if Flux has one: the old install keeps working until
/// the new one replaces it. Blocking, like [`install`].
pub fn update(
    config: &ServerConfig,
    progress: &(dyn Fn(Progress) + Sync),
    cancel: &AtomicBool,
) -> Result<(), String> {
    check(config)?;
    let dir = dir().ok_or(NO_DIRECTORY)?;
    Installer {
        dir,
        sources: Sources::default(),
        progress,
        cancel,
    }
    .install_with(config, true)
}

/// Removes what Flux installed for the server (its own Node.js and tools stay: other servers use
/// them). Waits for an install of the same server in progress.
pub fn uninstall(config: &ServerConfig) -> Result<(), String> {
    let dir = dir().ok_or(NO_DIRECTORY)?;
    uninstall_in(&dir, config)
}

fn uninstall_in(dir: &std::path::Path, config: &ServerConfig) -> Result<(), String> {
    let cancel = AtomicBool::new(false);
    let installer = Installer {
        dir: dir.to_path_buf(),
        sources: Sources::default(),
        progress: &|_| {},
        cancel: &cancel,
    };
    let _lock = installer.lock(&config.name)?;
    match fs::remove_dir_all(dir.join(&config.name)) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.to_string()),
    }
}

#[cfg(test)]
pub(in crate::services::install) mod tests {
    use super::*;
    use crate::services::install::{Fixture, installed_in};
    #[cfg(unix)]
    use crate::services::install::{is_executable, make_executable, sha256};
    #[cfg(unix)]
    use serde_json::{Value, json};
    use std::process::Command;
    use std::sync::Mutex;
    use std::sync::atomic::Ordering;
    use std::thread;

    fn quiet() -> impl Fn(Progress) + Sync {
        |_| {}
    }

    #[test]
    fn locks_of_dead_processes_are_taken_over() {
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let progress = quiet();
        let installer = Installer {
            dir: dir.path().to_path_buf(),
            sources: Sources::default(),
            progress: &progress,
            cancel: &cancel,
        };
        let lock = installer.lock("x").unwrap();
        assert!(dir.path().join(".locks/x").is_file());
        drop(lock);
        assert!(!dir.path().join(".locks/x").exists());

        // A lock left by a process that is gone (a pid far above the usual range).
        fs::write(dir.path().join(".locks/x"), "99999999").unwrap();
        let lock = installer.lock("x").unwrap();
        drop(lock);

        // Our own live lock: another install in this process waits, and cancel ends the wait.
        let held = installer.lock("y").unwrap();
        cancel.store(true, Ordering::Relaxed);
        assert_eq!(installer.lock("y").err().as_deref(), Some(CANCELED));
        drop(held);
    }

    pub(in crate::services::install) fn config(name: &str, install: Install) -> ServerConfig {
        ServerConfig {
            name: name.into(),
            command: format!("flux-test-{name}"),
            args: vec![],
            extensions: vec![],
            file_names: vec![],
            file_patterns: Vec::new(),
            initialization_options: None,
            settings: None,
            install: Some(install),
            env: Default::default(),
            secondary: false,
            activation: None,
        }
    }

    #[test]
    // The fixture is a macOS release: a tarball of a shell script that runs as the program.
    #[cfg(unix)]
    fn github_release_install_with_checksum_and_progress() {
        let fixture = Fixture::new();
        let arch = github_arch().unwrap();
        let file = format!("tool-{arch}.tar.gz");
        let archive = fixture.tarball(
            &format!("dl/{file}"),
            &[
                ("tool-1.0/tool", "#!/bin/sh\necho tool\n"),
                ("tool-1.0/README", "x"),
            ],
        );
        let hash = sha256(&archive).unwrap();
        fixture.write(&format!("dl/{file}.sha256"), format!("{hash}  {file}\n"));
        fixture.write(
            "api/repos/acme/tool/releases/latest",
            json!({
                "tag_name": "v1.0",
                "assets": [
                    { "name": file, "size": fs::metadata(&archive).unwrap().len(),
                      "browser_download_url": fixture.url(&format!("dl/{file}")) },
                    { "name": format!("{file}.sha256"), "size": 99,
                      "browser_download_url": fixture.url(&format!("dl/{file}.sha256")) },
                ],
            })
            .to_string(),
        );
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let reports = Mutex::new(Vec::new());
        let progress = |p: Progress| reports.lock().unwrap().push(p);
        let installer = Installer {
            dir: dir.path().to_path_buf(),
            sources: fixture.sources(),
            progress: &progress,
            cancel: &cancel,
        };
        let config = config(
            "tool",
            Install::GitHubRelease {
                repo: "acme/tool".into(),
                asset: "tool-{arch}.tar.gz".into(),
                bin: "tool".into(),
            },
        );
        installer.install_with(&config, false).unwrap();

        let command = installed_in(dir.path(), &config).unwrap();
        assert_eq!(command, dir.path().join("tool/bin/tool"));
        let output = Command::new(&command).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout), "tool\n");
        let manifest: Value = serde_json::from_str(
            &fs::read_to_string(dir.path().join("tool/install.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(manifest["version"], "v1.0");
        // Nothing left behind: no staging, no lock.
        assert_eq!(fs::read_dir(dir.path().join(".tmp")).unwrap().count(), 0);
        assert!(!dir.path().join(".locks/tool").exists());
        let seen = reports.lock().unwrap().clone();
        assert!(seen.iter().any(|p| p.text == "Downloading tool"));

        // A second install finds it in place and does nothing.
        installer.install_with(&config, false).unwrap();
    }

    #[test]
    // The fixture is a macOS clangd-style zip: `bin/<bin>` with a sibling `lib/` tree.
    #[cfg(unix)]
    fn github_release_with_bin_and_lib_installs_whole_tree_and_uninstalls_cleanly() {
        let fixture = Fixture::new();
        let file = "clangd-mac-23.1.0.zip";
        let archive = fixture.zip(
            &format!("dl/{file}"),
            &[
                (
                    "clangd_23.1.0/bin/clangd",
                    "#!/bin/sh\ncat \"$(dirname \"$0\")/../lib/clang/23/include/stddef.h\"\n",
                ),
                (
                    "clangd_23.1.0/lib/clang/23/include/stddef.h",
                    "typedef unsigned long size_t;\n",
                ),
                ("clangd_23.1.0/LICENSE.TXT", "Apache-2.0"),
            ],
        );
        fixture.write(
            "api/repos/clangd/clangd/releases/latest",
            json!({
                "tag_name": "23.1.0",
                "assets": [
                    { "name": file, "size": fs::metadata(&archive).unwrap().len(),
                      "browser_download_url": fixture.url(&format!("dl/{file}")) },
                ],
            })
            .to_string(),
        );
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let progress = quiet();
        let installer = Installer {
            dir: dir.path().to_path_buf(),
            sources: fixture.sources(),
            progress: &progress,
            cancel: &cancel,
        };
        let config = config(
            "clangd",
            Install::GitHubRelease {
                repo: "clangd/clangd".into(),
                asset: "clangd-mac-{tag}.zip".into(),
                bin: "clangd".into(),
            },
        );
        installer.install_with(&config, false).unwrap();

        let command = installed_in(dir.path(), &config).unwrap();
        assert_eq!(command, dir.path().join("clangd/bin/clangd"));
        assert!(is_executable(&command));
        let header = dir.path().join("clangd/lib/clang/23/include/stddef.h");
        assert!(header.is_file());
        // The binary runs and reads its sibling lib/ tree.
        let output = Command::new(&command).output().unwrap();
        assert!(output.status.success());
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "typedef unsigned long size_t;\n"
        );
        let manifest: Value = serde_json::from_str(
            &fs::read_to_string(dir.path().join("clangd/install.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(manifest["version"], "23.1.0");
        assert_eq!(fs::read_dir(dir.path().join(".tmp")).unwrap().count(), 0);
        assert!(!dir.path().join(".locks/clangd").exists());

        // Uninstall removes both bin/ and lib/ cleanly.
        uninstall_in(dir.path(), &config).unwrap();
        assert!(!dir.path().join("clangd").exists());
        assert!(installed_in(dir.path(), &config).is_none());
    }

    #[test]
    // The fixture is a macOS release: a tarball of a shell script that runs as the program.
    #[cfg(unix)]
    fn bad_checksums_and_missing_assets_fail_cleanly() {
        let fixture = Fixture::new();
        let arch = github_arch().unwrap();
        let file = format!("tool-{arch}.tar.gz");
        fixture.tarball(&format!("dl/{file}"), &[("tool", "#!/bin/sh\n")]);
        fixture.write(
            &format!("dl/{file}.sha256"),
            format!("{}  {file}\n", "0".repeat(64)),
        );
        fixture.write(
            "api/repos/acme/tool/releases/latest",
            json!({
                "tag_name": "v1",
                "assets": [
                    { "name": file, "browser_download_url": fixture.url(&format!("dl/{file}")) },
                    { "name": format!("{file}.sha256"),
                      "browser_download_url": fixture.url(&format!("dl/{file}.sha256")) },
                ],
            })
            .to_string(),
        );
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let progress = quiet();
        let installer = Installer {
            dir: dir.path().to_path_buf(),
            sources: fixture.sources(),
            progress: &progress,
            cancel: &cancel,
        };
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
        let err = installer
            .install_with(&tool("tool-{arch}.tar.gz"), false)
            .unwrap_err();
        assert!(err.starts_with("Checksum mismatch"), "{err}");
        let err = installer
            .install_with(&tool("other-{arch}.zip"), false)
            .unwrap_err();
        assert!(err.contains("No other-"), "{err}");
        assert!(installed_in(dir.path(), &tool("tool-{arch}.tar.gz")).is_none());
        assert_eq!(fs::read_dir(dir.path().join(".tmp")).unwrap().count(), 0);

        // No network (here: no such file) and a pattern with the version: the API error is shown.
        let missing = config(
            "gone",
            Install::GitHubRelease {
                repo: "acme/gone".into(),
                asset: "gone-{tag}.tar.gz".into(),
                bin: "gone".into(),
            },
        );
        let err = installer.install_with(&missing, false).unwrap_err();
        assert!(err.starts_with("Download failed"), "{err}");
    }

    #[test]
    // The fixture is the macOS and Linux Node.js: a `.tar.xz` with `bin/node` (Windows': a `.zip`).
    #[cfg(unix)]
    fn node_downloads_from_its_dist_with_checksum() {
        // Node.js itself, from a fake dist: index, checksums, tarball with bin/node.
        let fixture = Fixture::new();
        let (os, arch) = node_platform().unwrap();
        let version = "v24.0.0";
        let name = format!("node-{version}-{os}-{arch}");
        let tar_name = format!("{name}.tar.xz");
        let source = tempfile::tempdir().unwrap();
        let node = source.path().join(&name).join("bin").join("node");
        fs::create_dir_all(node.parent().unwrap()).unwrap();
        fs::write(&node, "#!/bin/sh\necho v24\n").unwrap();
        make_executable(&node).unwrap();
        let archive = fixture
            .root
            .path()
            .join("node")
            .join(version)
            .join(&tar_name);
        fs::create_dir_all(archive.parent().unwrap()).unwrap();
        let status = Command::new("tar")
            .arg("-cJf")
            .arg(&archive)
            .arg("-C")
            .arg(source.path())
            .arg(&name)
            .status()
            .unwrap();
        assert!(status.success());
        let hash = sha256(&archive).unwrap();
        fixture.write(
            &format!("node/{version}/SHASUMS256.txt"),
            format!("{hash}  {tar_name}\n"),
        );
        let file_key = match os {
            "darwin" => format!("osx-{arch}-tar"),
            os => format!("{os}-{arch}"),
        };
        fixture.write(
            "node/index.json",
            json!([{ "version": version, "lts": "Test", "files": [file_key] }]).to_string(),
        );
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let progress = quiet();
        let installer = Installer {
            dir: dir.path().to_path_buf(),
            sources: fixture.sources(),
            progress: &progress,
            cancel: &cancel,
        };
        let home = installer.ensure_node().unwrap();
        assert!(is_executable(&home.join("bin/node")));
        let manifest = fs::read_to_string(home.join("install.json")).unwrap();
        assert!(manifest.contains(version));
        // Already there: no second download.
        fs::remove_file(&archive).unwrap();
        installer.ensure_node().unwrap();
    }

    #[test]
    fn cancel_stops_before_downloading() {
        let fixture = Fixture::new();
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(true);
        let progress = quiet();
        let installer = Installer {
            dir: dir.path().to_path_buf(),
            sources: fixture.sources(),
            progress: &progress,
            cancel: &cancel,
        };
        let config = config(
            "tool",
            Install::GitHubRelease {
                repo: "acme/tool".into(),
                // Named for the Rust target: Windows has its own asset.
                asset: "tool-{arch}-apple-darwin.tar.gz".into(),
                bin: "tool".into(),
            },
        );
        assert_eq!(
            installer.install_with(&config, false).err().as_deref(),
            Some(CANCELED)
        );
    }

    #[test]
    fn check_explains_what_is_missing() {
        let npm = config(
            "x",
            Install::Npm {
                packages: vec!["x".into()],
                bin: "x".into(),
            },
        );
        assert_eq!(check(&npm), Ok(()));
        let mut none = npm.clone();
        none.install = None;
        assert_eq!(check(&none), Err(NO_INSTALLER.to_string()));
        let go = config(
            "gopls",
            Install::GoInstall {
                package: "golang.org/x/tools/gopls".into(),
                bin: "gopls".into(),
            },
        );
        let expected = match find_tool("go") {
            Some(_) => Ok(()),
            None => Err(NEEDS_GO.to_string()),
        };
        assert_eq!(check(&go), expected);
    }

    /// The recipes that the author's machine doesn't need (it has rust-analyzer and gopls), for
    /// real, into a temporary directory.
    #[test]
    #[ignore]
    fn real_rust_analyzer_from_github_and_gopls_from_go() {
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let progress = |p: Progress| eprintln!("{} {:?}", p.text, p.fraction);
        let installer = Installer {
            dir: dir.path().to_path_buf(),
            sources: Sources::default(),
            progress: &progress,
            cancel: &cancel,
        };
        let recipe = Install::GitHubRelease {
            repo: "rust-lang/rust-analyzer".into(),
            asset: "rust-analyzer-{arch}-apple-darwin.gz".into(),
            bin: "rust-analyzer".into(),
        };
        installer.run_recipe("rust-analyzer", &recipe).unwrap();
        let output = Command::new(dir.path().join("rust-analyzer/bin/rust-analyzer"))
            .arg("--version")
            .output()
            .unwrap();
        eprintln!("{}", String::from_utf8_lossy(&output.stdout));
        assert!(output.status.success());

        if find_tool("go").is_some() {
            let recipe = Install::GoInstall {
                package: "golang.org/x/tools/gopls".into(),
                bin: "gopls".into(),
            };
            installer.run_recipe("gopls", &recipe).unwrap();
            let output = Command::new(dir.path().join("gopls/bin/gopls"))
                .arg("version")
                .output()
                .unwrap();
            eprintln!("{}", String::from_utf8_lossy(&output.stdout));
            assert!(output.status.success());
            let manifest = fs::read_to_string(dir.path().join("gopls/install.json")).unwrap();
            assert!(manifest.contains("\"version\": \"v"), "{manifest}");
        }
    }

    /// Two installs of one server at once (two windows): one downloads, the other waits and finds
    /// it installed.
    #[test]
    #[ignore]
    fn real_concurrent_installs_wait_for_each_other() {
        let dir = tempfile::tempdir().unwrap();
        let config = crate::fixtures::default_servers()
            .into_iter()
            .find(|c| c.name == "taplo")
            .unwrap();
        let downloads = Mutex::new(0);
        thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    let cancel = AtomicBool::new(false);
                    let downloaded = AtomicBool::new(false);
                    let progress = |p: Progress| {
                        if p.text == "Downloading taplo" {
                            downloaded.store(true, Ordering::Relaxed);
                        }
                    };
                    let installer = Installer {
                        dir: dir.path().to_path_buf(),
                        sources: Sources::default(),
                        progress: &progress,
                        cancel: &cancel,
                    };
                    installer.install_with(&config, false).unwrap();
                    if downloaded.load(Ordering::Relaxed) {
                        *downloads.lock().unwrap() += 1;
                    }
                });
            }
        });
        assert_eq!(*downloads.lock().unwrap(), 1);
        assert!(installed_in(dir.path(), &config).is_some());
    }
}
