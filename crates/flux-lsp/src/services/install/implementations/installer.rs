use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{env, fs, thread};

use flux_platform::process::Background;
use serde_json::{Value, json};

use crate::config::{Install, ServerConfig, search_path_env};
use crate::services::install::{
    CANCELED, Installer, Lock, NEEDS_GO, NO_INSTALLER, NodePaths, Progress, Staging, UNSUPPORTED,
    expand_asset, find_asset, find_binary, find_tool, github_arch, installed_in, is_executable,
    last_line, latest_lts, lock_is_stale, make_executable, module_version, node_archive,
    node_platform, npm_command, package_name, prepend_path, program_name, recipe_key, shasum_for,
    unpack, verify_sha256, windows_asset, write_manifest,
};

/// Leftovers of interrupted installs in `.tmp` older than this are removed.
const TEMP_MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);

const POLL: Duration = Duration::from_millis(150);

const USER_AGENT: &str = concat!("Flux/", env!("CARGO_PKG_VERSION"));

impl Installer<'_> {
    /// `force` — install even if this recipe is already installed (update).
    pub(in crate::services::install) fn install_with(
        &self,
        config: &ServerConfig,
        force: bool,
    ) -> Result<(), String> {
        let recipe = config.install.as_ref().ok_or(NO_INSTALLER)?;
        fs::create_dir_all(&self.dir)
            .map_err(|err| format!("Can't create {}: {err}", self.dir.display()))?;
        self.clean_temp();
        let _lock = self.lock(&config.name)?;
        // Another window or Flux process may have installed it while we waited.
        if force || installed_in(&self.dir, config).is_none() {
            self.run_recipe(&config.name, recipe)?;
        }
        if config.name == "bash-language-server" {
            // Without shellcheck the server still works, only without diagnostics.
            self.install_shellcheck().ok();
        }
        Ok(())
    }

    pub(in crate::services::install) fn run_recipe(
        &self,
        name: &str,
        recipe: &Install,
    ) -> Result<(), String> {
        let key = recipe_key(recipe);
        match recipe {
            Install::Npm { packages, bin } => self.npm(name, packages, bin, &key),
            Install::GitHubRelease { repo, asset, bin } => {
                self.github(name, repo, asset, bin, &key)
            }
            Install::GitHubArchive { .. } | Install::PyPi { .. } => Err(UNSUPPORTED.into()),
            Install::GoInstall { package, bin } => self.go_install(name, package, bin, &key),
            Install::Rustup {
                component,
                fallback,
            } => {
                if self.rustup(component)? {
                    return Ok(());
                }
                self.run_recipe(name, fallback)
            }
        }
    }

    fn report(&self, text: impl Into<String>, fraction: Option<f32>) {
        (self.progress)(Progress {
            text: text.into(),
            fraction,
        });
    }

    fn check_cancel(&self) -> Result<(), String> {
        match self.cancel.load(Ordering::Relaxed) {
            true => Err(CANCELED.into()),
            false => Ok(()),
        }
    }

    // --- Recipes ---

    /// npm packages into `<dir>/<name>` with Flux's Node.js.
    fn npm(&self, name: &str, packages: &[String], bin: &str, key: &str) -> Result<(), String> {
        let node = self.ensure_node()?;
        let staging = self.staging(name)?;
        self.report(format!("Installing {name}"), None);
        let paths = NodePaths::of(&node, WINDOWS);
        let mut command = Command::new(&paths.node);
        command
            .background()
            .arg(&paths.npm_cli)
            .args(["install", "--no-audit", "--no-fund", "--no-update-notifier"])
            .args(["--loglevel=error", "--prefix"])
            .arg(staging.path())
            .arg("--cache")
            .arg(self.dir.join(".npm-cache"))
            .args(packages)
            .current_dir(staging.path())
            .env("PATH", prepend_path(&paths.bin));
        self.run(&mut command, "npm install")?;
        let command = npm_command(staging.path(), bin, WINDOWS);
        if !is_executable(&command) {
            return Err(format!("npm installed no {bin}"));
        }
        let versions: serde_json::Map<String, Value> = packages
            .iter()
            .map(|spec| {
                let package = package_name(spec);
                let manifest = staging
                    .path()
                    .join("node_modules")
                    .join(package)
                    .join("package.json");
                let version = fs::read_to_string(manifest)
                    .ok()
                    .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                    .and_then(|json| json["version"].as_str().map(str::to_string));
                (package.to_string(), json!(version))
            })
            .collect();
        write_manifest(
            staging.path(),
            json!({ "recipe": key, "packages": versions }),
        )?;
        self.commit(staging, name)
    }

    /// A binary from the latest GitHub release of `repo` into `<dir>/<name>/bin`.
    fn github(
        &self,
        name: &str,
        repo: &str,
        asset: &str,
        bin: &str,
        key: &str,
    ) -> Result<(), String> {
        let arch = github_arch().ok_or(UNSUPPORTED)?;
        let windows_asset = WINDOWS.then(|| windows_asset(asset)).flatten();
        let asset = match &windows_asset {
            Some(windows_asset) => windows_asset.as_str(),
            None if WINDOWS => return Err(UNSUPPORTED.into()),
            None => asset,
        };
        let bin = &program_name(bin, WINDOWS);
        self.report(format!("Looking up the latest {name}"), None);
        let release = self.fetch(&format!(
            "{}/repos/{repo}/releases/latest",
            self.sources.github_api
        ));
        let (file, url, size, checksum, version) = match release {
            Ok(text) => {
                let release: Value = serde_json::from_str(&text)
                    .map_err(|err| format!("Unexpected answer from GitHub: {err}"))?;
                let tag = release["tag_name"].as_str().unwrap_or_default().to_string();
                let file = expand_asset(asset, arch, &tag);
                let found = find_asset(&release, &file)
                    .ok_or_else(|| format!("No {file} in the latest {name} release"))?;
                let checksum = find_asset(&release, &format!("{file}.sha256"));
                (file, found.0, found.1, checksum.map(|c| c.0), tag)
            }
            // The API allows 60 requests an hour without a token; the "latest" link has no limit,
            // but works only for file names without the version in them.
            Err(_) if !asset.contains("{tag}") => {
                let file = expand_asset(asset, arch, "");
                let url = format!(
                    "{}/{repo}/releases/latest/download/{file}",
                    self.sources.github
                );
                (file, url, None, None, "latest".to_string())
            }
            Err(err) => return Err(err),
        };
        let staging = self.staging(name)?;
        let archive = staging.path().join(&file);
        self.download(&url, &archive, &format!("Downloading {name}"), size)?;
        if let Some(checksum_url) = checksum {
            let text = self.fetch(&checksum_url)?;
            let expected = text.split_whitespace().next().unwrap_or_default();
            verify_sha256(&archive, expected)?;
        }
        self.report(format!("Unpacking {name}"), None);
        let unpacked = staging.path().join("unpacked");
        unpack(&archive, &unpacked)?;
        let binary = find_binary(&unpacked, bin).ok_or_else(|| format!("No {bin} in {file}"))?;
        let manifest = json!({ "recipe": key, "version": version, "asset": file });
        if let Some(root) = tree_root_with_lib(&binary) {
            make_executable(&binary)?;
            write_manifest(&root, manifest)?;
            return self.commit_dir(&root, name);
        }
        let bin_dir = staging.path().join("bin");
        fs::create_dir_all(&bin_dir).map_err(|err| err.to_string())?;
        let target = bin_dir.join(bin);
        fs::rename(&binary, &target).map_err(|err| err.to_string())?;
        make_executable(&target)?;
        fs::remove_dir_all(&unpacked).ok();
        fs::remove_file(&archive).ok();
        write_manifest(staging.path(), manifest)?;
        self.commit(staging, name)
    }

    /// `go install package@latest` into `<dir>/<name>/bin`.
    fn go_install(&self, name: &str, package: &str, bin: &str, key: &str) -> Result<(), String> {
        let go = find_tool("go").ok_or(NEEDS_GO)?;
        let staging = self.staging(name)?;
        let bin_dir = staging.path().join("bin");
        self.report(format!("Building {name} with Go"), None);
        let mut command = Command::new(&go);
        command
            .background()
            .args(["install", &format!("{package}@latest")])
            .current_dir(staging.path())
            .env("GOBIN", &bin_dir)
            .env("PATH", search_path_env());
        self.run(&mut command, "go install")?;
        let binary = bin_dir.join(program_name(bin, WINDOWS));
        if !is_executable(&binary) {
            return Err(format!("go install built no {bin}"));
        }
        let version = Command::new(&go)
            .background()
            .args(["version", "-m"])
            .arg(&binary)
            .env("PATH", search_path_env())
            .output()
            .ok()
            .and_then(|output| module_version(&String::from_utf8_lossy(&output.stdout)));
        write_manifest(staging.path(), json!({ "recipe": key, "version": version }))?;
        self.commit(staging, name)
    }

    /// `rustup component add`; `false` — there is no rustup, or it couldn't add the component.
    fn rustup(&self, component: &str) -> Result<bool, String> {
        let Some(rustup) = find_tool("rustup") else {
            return Ok(false);
        };
        self.report(format!("Installing {component} with rustup"), None);
        let mut add = Command::new(&rustup);
        add.background()
            .args(["component", "add", component])
            .env("PATH", search_path_env());
        if self.run(&mut add, "rustup").is_err() {
            return Ok(false);
        }
        let found = Command::new(&rustup)
            .background()
            .args(["which", component])
            .env("PATH", search_path_env())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        Ok(found)
    }

    /// shellcheck for bash-language-server, unless the machine has one.
    fn install_shellcheck(&self) -> Result<(), String> {
        let name = "shellcheck";
        let installed = self
            .dir
            .join(name)
            .join("bin")
            .join(program_name(name, WINDOWS));
        if find_tool(name).is_some() || is_executable(&installed) {
            return Ok(());
        }
        let _lock = self.lock(name)?;
        let recipe = Install::GitHubRelease {
            repo: "koalaman/shellcheck".into(),
            asset: "shellcheck-{tag}.darwin.{arch}.tar.xz".into(),
            bin: name.into(),
        };
        self.run_recipe(name, &recipe)
    }

    /// Flux's Node.js (`<dir>/node`): the latest LTS, downloaded and checked against the release's
    /// `SHASUMS256.txt` the first time an npm server is installed.
    pub(in crate::services::install) fn ensure_node(&self) -> Result<PathBuf, String> {
        let home = self.dir.join("node");
        if is_executable(&NodePaths::of(&home, WINDOWS).node) {
            return Ok(home);
        }
        let _lock = self.lock("node")?;
        if is_executable(&NodePaths::of(&home, WINDOWS).node) {
            return Ok(home);
        }
        let (os, arch) = node_platform().ok_or(UNSUPPORTED)?;
        self.report("Looking up Node.js", None);
        let index = self.fetch(&format!("{}/index.json", self.sources.node_dist))?;
        let version = latest_lts(&index, os, arch).ok_or("No Node.js LTS for this system")?;
        let file = node_archive(&version, os, arch);
        let shasums = self.fetch(&format!(
            "{}/{version}/SHASUMS256.txt",
            self.sources.node_dist
        ))?;
        let expected = shasum_for(&shasums, &file)
            .ok_or_else(|| format!("No checksum for {file}"))?
            .to_string();
        let staging = self.staging("node")?;
        let archive = staging.path().join(&file);
        let url = format!("{}/{version}/{file}", self.sources.node_dist);
        self.download(
            &url,
            &archive,
            &format!("Downloading Node.js {version}"),
            None,
        )?;
        verify_sha256(&archive, &expected)?;
        self.report("Unpacking Node.js", None);
        let unpacked = staging.path().join("unpacked");
        unpack(&archive, &unpacked)?;
        let root = unpacked.join(format!("node-{version}-{os}-{arch}"));
        if !is_executable(&NodePaths::of(&root, WINDOWS).node) {
            return Err(format!("No node in {file}"));
        }
        write_manifest(&root, json!({ "source": "nodejs.org", "version": version }))?;
        self.commit_dir(&root, "node")?;
        Ok(home)
    }

    // --- Steps ---

    /// Downloads `url` to `to`, reporting the share done (by the file's size so far) and stopping
    /// on cancel.
    fn download(&self, url: &str, to: &Path, label: &str, size: Option<u64>) -> Result<(), String> {
        self.check_cancel()?;
        self.report(label, Some(0.));
        let size = size.or_else(|| self.content_length(url));
        let mut command = Command::new("curl");
        command
            .background()
            .args([
                "-fL",
                "-sS",
                "--retry",
                "2",
                "--connect-timeout",
                "20",
                "-A",
                USER_AGENT,
            ])
            .arg("-o")
            .arg(to)
            .arg(url);
        let report = || {
            let done = fs::metadata(to).map_or(0, |m| m.len());
            if let Some(size) = size.filter(|&size| size > 0) {
                self.report(label, Some((done as f32 / size as f32).min(1.)));
            }
        };
        self.run_with(&mut command, "Download", report)
    }

    /// The size of what `url` serves (after redirects), if the server says.
    fn content_length(&self, url: &str) -> Option<u64> {
        let output = Command::new("curl")
            .background()
            .args(["-sIL", "--connect-timeout", "20", "-A", USER_AGENT, url])
            .stdin(Stdio::null())
            .output()
            .ok()?;
        // The last one: the headers of every redirect come first.
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .rev()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.trim()
                    .eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse().ok())?
            })
    }

    /// A small text resource (release info, checksums, Node.js index).
    fn fetch(&self, url: &str) -> Result<String, String> {
        self.check_cancel()?;
        let output = Command::new("curl")
            .background()
            .args(["-fL", "-sS", "--retry", "2", "--connect-timeout", "20"])
            .args(["--max-time", "60", "-A", USER_AGENT])
            .args(["-H", "Accept: application/vnd.github+json", url])
            .stdin(Stdio::null())
            .output()
            .map_err(|err| format!("Can't run curl: {err}"))?;
        if !output.status.success() {
            let message = last_line(&String::from_utf8_lossy(&output.stderr));
            return Err(format!("Download failed: {message}"));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn run(&self, command: &mut Command, what: &str) -> Result<(), String> {
        self.run_with(command, what, || {})
    }

    /// Runs `command`, calling `tick` while it works, killing it on cancel. Its output is collected
    /// on threads (a chatty npm would otherwise fill the pipe and stall); the last line goes into
    /// the error.
    fn run_with(&self, command: &mut Command, what: &str, tick: impl Fn()) -> Result<(), String> {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command
            .spawn()
            .map_err(|err| format!("Can't run {what}: {err}"))?;
        let output = Arc::new(Mutex::new(String::new()));
        let readers: Vec<_> = [
            child
                .stdout
                .take()
                .map(|out| Box::new(out) as Box<dyn Read + Send>),
            child
                .stderr
                .take()
                .map(|err| Box::new(err) as Box<dyn Read + Send>),
        ]
        .into_iter()
        .flatten()
        .map(|stream| {
            let output = output.clone();
            thread::spawn(move || {
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    if let Ok(mut output) = output.lock()
                        && !line.trim().is_empty()
                    {
                        output.push_str(&line);
                        output.push('\n');
                    }
                }
            })
        })
        .collect();
        let status = loop {
            if self.cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(CANCELED.into());
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => {
                    tick();
                    thread::sleep(POLL);
                }
                Err(err) => return Err(format!("{what}: {err}")),
            }
        };
        for reader in readers {
            let _ = reader.join();
        }
        if status.success() {
            return Ok(());
        }
        let output = output.lock().map(|o| o.clone()).unwrap_or_default();
        let message = last_line(&output);
        Err(match message.is_empty() {
            true => format!("{what} failed ({status})"),
            false => format!("{what} failed: {message}"),
        })
    }

    /// Waits for other installs of `name` (this or another Flux process), then holds the lock until
    /// dropped. A lock whose process is gone, or that is very old, is taken over.
    pub(in crate::services::install) fn lock(&self, name: &str) -> Result<Lock, String> {
        let locks = self.dir.join(".locks");
        fs::create_dir_all(&locks).map_err(|err| err.to_string())?;
        let path = locks.join(name);
        let mut waiting = false;
        loop {
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(mut file) => {
                    use std::io::Write;
                    let _ = write!(file, "{}", std::process::id());
                    return Ok(Lock { path });
                }
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                    if lock_is_stale(&path) {
                        fs::remove_file(&path).ok();
                        continue;
                    }
                    if !waiting {
                        self.report(format!("Waiting for another install of {name}"), None);
                        waiting = true;
                    }
                    self.check_cancel()?;
                    thread::sleep(POLL * 2);
                }
                Err(err) => return Err(format!("Can't lock {name}: {err}")),
            }
        }
    }

    /// A fresh directory in `.tmp` for an install of `name`; removed unless committed.
    fn staging(&self, name: &str) -> Result<Staging, String> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path = self
            .dir
            .join(".tmp")
            .join(format!("{name}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&path)
            .map_err(|err| format!("Can't create {}: {err}", path.display()))?;
        Ok(Staging { path })
    }

    fn commit(&self, staging: Staging, name: &str) -> Result<(), String> {
        let result = self.commit_dir(staging.path(), name);
        drop(staging);
        result
    }

    /// Puts `from` in place of `<dir>/<name>` with renames: a reader sees the old install or the
    /// new one, never half of either.
    fn commit_dir(&self, from: &Path, name: &str) -> Result<(), String> {
        self.check_cancel()?;
        let target = self.dir.join(name);
        let old = self.dir.join(".tmp").join(format!(
            "{name}-old-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let replaced = target.exists() && fs::rename(&target, &old).is_ok();
        if let Err(err) = fs::rename(from, &target) {
            if replaced {
                fs::rename(&old, &target).ok();
            }
            return Err(format!("Can't install {name}: {err}"));
        }
        if replaced {
            fs::remove_dir_all(&old).ok();
        }
        Ok(())
    }

    /// Removes what interrupted installs left in `.tmp` long ago.
    fn clean_temp(&self) {
        let Ok(entries) = fs::read_dir(self.dir.join(".tmp")) else {
            return;
        };
        for entry in entries.flatten() {
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|modified| modified.elapsed().ok())
                .is_some_and(|age| age > TEMP_MAX_AGE);
            if old {
                fs::remove_dir_all(entry.path()).ok();
            }
        }
    }
}

/// If `binary` sits in a `bin/` directory that has a sibling `lib/` directory (as LLVM's `clangd`
/// releases do, with builtin headers under `lib/clang/<version>/include`), returns that tree's
/// root so the whole tree (`bin/` and `lib/`) is installed together.
fn tree_root_with_lib(binary: &Path) -> Option<PathBuf> {
    let bin_dir = binary.parent()?;
    if bin_dir.file_name() != Some(std::ffi::OsStr::new("bin")) {
        return None;
    }
    let root = bin_dir.parent()?;
    root.join("lib").is_dir().then(|| root.to_path_buf())
}

/// Flux runs on Windows: the programs are `.exe`, npm's are `.cmd`, Node.js is laid out otherwise.
pub(in crate::services::install) const WINDOWS: bool = cfg!(windows);
