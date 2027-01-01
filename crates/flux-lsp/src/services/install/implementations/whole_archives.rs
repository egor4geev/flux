//! Archives unpacked whole. What is in them is somebody else's: nothing may land outside of the
//! folder they are unpacked into, by a name or through a link.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::Path;
use std::process::Command;

use flux_platform::path_style::canonicalize;
use flux_platform::process::Background;
use serde_json::{Value, json};

use crate::services::install::{
    CANCELED, Installer, OFFLINE, UNSUPPORTED, asset_digest, expand_asset, find_asset,
    make_executable, recipe_entry, system, verify_sha256, write_manifest,
};

/// More than any of the adapters many times over: an archive that grows on and on is stopped.
const MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;

const MAX_FILES: usize = 100_000;

/// The archive isn't what it says it is, or somebody has made it to do harm.
const UNSAFE: &str = "The archive has files outside of its own folder";

const TOO_LARGE: &str = "The archive is too large";

impl Installer<'_> {
    /// The archive of the latest GitHub release of `repo` for this system into `<dir>/<name>`.
    pub(in crate::services::install) fn github_archive(
        &self,
        name: &str,
        repo: &str,
        assets: &BTreeMap<String, String>,
        entry: &str,
        key: &str,
    ) -> Result<(), String> {
        let pattern = (assets.get(system()).or_else(|| assets.get("any"))).ok_or(UNSUPPORTED)?;
        self.report(format!("Looking up the latest {name}"), None);
        let latest = format!("{}/repos/{repo}/releases/latest", self.sources.github_api);
        let (tag, file, url, size, digest) = match self.fetch(&latest) {
            Ok(text) => {
                let release: Value = serde_json::from_str(&text)
                    .map_err(|err| format!("Unexpected answer from GitHub: {err}"))?;
                let tag = release["tag_name"].as_str().unwrap_or_default().to_string();
                let file = expand_asset(pattern, "", &tag);
                let (url, size) = find_asset(&release, &file)
                    .ok_or_else(|| format!("No {file} in the latest {name} release"))?;
                let digest = asset_digest(&release, &file)?;
                (tag, file, url, size, digest)
            }
            // The API allows 60 requests an hour from one address, and an office has one for all.
            // The release's page has no such limit; it says no checksum either.
            Err(why) if why == OFFLINE || why == CANCELED => return Err(why),
            Err(why) => {
                let tag = self.latest_tag(repo).map_err(|_| why)?;
                let file = expand_asset(pattern, "", &tag);
                let github = &self.sources.github;
                let url = format!("{github}/{repo}/releases/download/{tag}/{file}");
                (tag, file, url, None, None)
            }
        };
        let manifest = json!({
            "recipe": key, "version": tag, "asset": file, "sha256": digest,
        });
        self.whole(name, name, (&url, size, digest.as_deref()), entry, manifest)
    }

    /// Downloads the archive, checks it against its SHA-256, unpacks it and puts it into
    /// `<dir>/<folder>`.
    pub(in crate::services::install) fn whole(
        &self,
        name: &str,
        folder: &str,
        (url, size, sha256): (&str, Option<u64>, Option<&str>),
        entry: &str,
        manifest: Value,
    ) -> Result<(), String> {
        let file = manifest["asset"].as_str().unwrap_or_default();
        if file.is_empty() || file.contains(['/', '\\', ':']) {
            return Err(format!("No {file} in the latest {name} release"));
        }
        let staging = self.staging(folder)?;
        let archive = staging.path().join(file);
        self.download(url, &archive, &format!("Downloading {name}"), size)?;
        if let Some(sha256) = sha256 {
            verify_sha256(&archive, sha256)?;
        }
        self.report(format!("Unpacking {name}"), None);
        let home = staging.path().join("unpacked");
        self.unpack_whole(&archive, &home)?;
        let started = recipe_entry(&home, entry);
        if !started.exists() {
            return Err(format!("No {entry} in {file}"));
        }
        if started.is_file() {
            make_executable(&started)?;
        }
        write_manifest(&home, manifest)?;
        self.commit_dir(&home, folder)
    }

    /// Unpacks `archive` into the new folder `into`.
    pub(in crate::services::install) fn unpack_whole(
        &self,
        archive: &Path,
        into: &Path,
    ) -> Result<(), String> {
        fs::create_dir(into).map_err(|err| err.to_string())?;
        // macOS' and Windows' own `tar` reads zips too; a wheel and a `.vsix` are zips.
        let zip = cfg!(target_os = "linux")
            && [".zip", ".vsix", ".whl"]
                .iter()
                .any(|end| archive.to_string_lossy().ends_with(end));
        let program = |name: &str, args: &[&str]| {
            let mut command = Command::new(name);
            command.background().args(args).arg(archive);
            if !cfg!(windows) {
                // Started from the Finder Flux has no locale, and names that aren't ASCII are an
                // error without one.
                let locale = match cfg!(target_os = "macos") {
                    true => "en_US.UTF-8",
                    false => "C.UTF-8",
                };
                command.env("LC_ALL", locale);
            }
            command
        };
        let mut listing = match zip {
            true => program("unzip", &["-Z1"]),
            false => program("tar", &["-tf"]),
        };
        check_names(&self.run(&mut listing, "Unpacking")?.text())?;
        let mut unpacking = match zip {
            true => program("unzip", &["-q"]),
            false => program("tar", &["-xf"]),
        };
        unpacking.arg(if zip { "-d" } else { "-C" }).arg(into);
        let grown = || match weigh(into) > MAX_BYTES {
            true => Err(TOO_LARGE.to_string()),
            false => Ok(()),
        };
        self.watch(&mut unpacking, "Unpacking", grown)?
            .check("Unpacking")?;
        grown()?;
        check_links(into)
    }
}

/// Every name of the archive stays in the folder, and is there once.
pub(in crate::services::install) fn check_names(listing: &str) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for name in listing.lines() {
        let drive = cfg!(windows) && (name.contains(':') || name.starts_with('\\'));
        if name.starts_with('/') || drive || name.split(['/', '\\']).any(|part| part == "..") {
            return Err(UNSAFE.into());
        }
        // A folder may be named with every file in it.
        if !name.ends_with('/') && !seen.insert(name) {
            return Err("The archive is damaged: it has a file twice".into());
        }
    }
    match seen.len() > MAX_FILES {
        true => Err(TOO_LARGE.into()),
        false => Ok(()),
    }
}

/// The links of the unpacked archive lead to its own files; nothing in it is a pipe or a device.
fn check_links(root: &Path) -> Result<(), String> {
    let real = canonicalize(root).map_err(|err| err.to_string())?;
    let mut names: HashMap<(u64, u64), (u64, u64)> = HashMap::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).map_err(|err| err.to_string())? {
            let path = entry.map_err(|err| err.to_string())?.path();
            let meta = path.symlink_metadata().map_err(|err| err.to_string())?;
            if meta.is_symlink() {
                if !canonicalize(&path).is_ok_and(|end| end.starts_with(&real)) {
                    return Err(UNSAFE.into());
                }
            } else if meta.is_dir() {
                folders.push(path);
            } else if !meta.is_file() {
                return Err(UNSAFE.into());
            } else if let Some((file, links)) = hard_links(&meta) {
                names.entry(file).or_insert((links, 0)).1 += 1;
            }
        }
    }
    // A file with more names than there are here has one somewhere else.
    match names.values().any(|(links, here)| links != here) {
        true => Err(UNSAFE.into()),
        false => Ok(()),
    }
}

/// The file by its device and number, and how many names it has, if more than one.
#[cfg(unix)]
fn hard_links(meta: &fs::Metadata) -> Option<((u64, u64), u64)> {
    use std::os::unix::fs::MetadataExt;
    (meta.nlink() > 1).then(|| ((meta.dev(), meta.ino()), meta.nlink()))
}

#[cfg(not(unix))]
fn hard_links(_: &fs::Metadata) -> Option<((u64, u64), u64)> {
    None
}

/// The bytes of all the files in the folder.
fn weigh(folder: &Path) -> u64 {
    let mut bytes = 0;
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            match entry.metadata() {
                Ok(meta) if meta.is_dir() => folders.push(entry.path()),
                Ok(meta) => bytes += meta.len(),
                Err(_) => {}
            }
        }
    }
    bytes
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::sync::atomic::AtomicBool;

    use super::*;
    #[cfg(unix)]
    use crate::config::Install;
    #[cfg(unix)]
    use crate::services::install::{Fixture, Progress};

    #[test]
    fn names_that_leave_the_folder_are_refused() {
        for name in ["../x", "a/../../x", "/etc/x", r"a\..\..\x", "a/..", ".."] {
            assert_eq!(check_names(name), Err(UNSAFE.into()), "{name}");
        }
        assert_eq!(check_names("./\n./a/\n./a/b..c\n./a/...\n./a/\n"), Ok(()));
        assert!(check_names("a/b\na/c\na/b\n").is_err());
        assert_eq!(check_names("диск/файл\n"), Ok(()));
    }

    #[cfg(unix)]
    fn install(fixture: &Fixture, dir: &Path, recipe: &Install) -> Result<(), String> {
        let cancel = AtomicBool::new(false);
        let progress = |_: Progress| {};
        let installer = Installer {
            dir: dir.to_path_buf(),
            sources: fixture.sources(),
            progress: &progress,
            cancel: &cancel,
        };
        installer
            .install_tool("tool", recipe, None)
            .map(|entry| assert!(entry.starts_with(dir), "{}", entry.display()))
    }

    #[cfg(unix)]
    fn recipe(asset: &str) -> Install {
        Install::GitHubArchive {
            repo: "acme/tool".into(),
            assets: [("any".to_string(), asset.to_string())].into(),
            entry: "ext/bin/tool".into(),
        }
    }

    /// A release with one archive; `digest` — what GitHub says of it, by its real one.
    #[cfg(unix)]
    fn release(fixture: &Fixture, file: &str, digest: impl Fn(String) -> Value) {
        let sum = crate::services::install::sha256(&fixture.root.path().join("dl").join(file));
        let answer = json!({ "tag_name": "v1.2", "assets": [{
            "name": file,
            "browser_download_url": fixture.url(&format!("dl/{file}")),
            "digest": digest(sum.unwrap()),
        }]});
        fixture.write("api/repos/acme/tool/releases/latest", answer.to_string());
    }

    #[test]
    #[cfg(unix)]
    fn an_archive_is_installed_whole() {
        let fixture = Fixture::new();
        fixture.tarball(
            "dl/tool-1.2.tar.gz",
            &[("ext/bin/tool", "#!/bin/sh\n"), ("ext/lib/данные", "x")],
        );
        release(&fixture, "tool-1.2.tar.gz", |sum| {
            json!(format!("sha256:{sum}"))
        });
        let dir = tempfile::tempdir().unwrap();
        let recipe = recipe("tool-{version}.tar.gz");
        install(&fixture, dir.path(), &recipe).unwrap();
        let home = dir.path().join("tool");
        assert_eq!(
            fs::read_to_string(home.join("ext/lib/данные")).unwrap(),
            "x"
        );
        let manifest = fs::read_to_string(home.join("install.json")).unwrap();
        let manifest: Value = serde_json::from_str(&manifest).unwrap();
        assert_eq!(manifest["version"], "v1.2");
        assert_eq!(manifest["sha256"].as_str().unwrap().len(), 64);
        assert_eq!(fs::read_dir(dir.path().join(".tmp")).unwrap().count(), 0);
        // It is there already: nothing is asked for.
        fs::remove_dir_all(fixture.root.path().join("api")).unwrap();
        install(&fixture, dir.path(), &recipe).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn a_vsix_keeps_its_rights_and_a_wrong_sum_stops_it() {
        use std::os::unix::fs::PermissionsExt;
        let fixture = Fixture::new();
        let zip = fixture.zip("dl/plain.zip", &[("ext/bin/tool", "x"), ("ext/run", "y")]);
        fs::rename(zip, fixture.root.path().join("dl/tool.vsix")).unwrap();
        release(&fixture, "tool.vsix", |sum| json!(format!("sha256:{sum}")));
        let dir = tempfile::tempdir().unwrap();
        install(&fixture, dir.path(), &recipe("tool.vsix")).unwrap();
        let mode = |file: &str| {
            let path = dir.path().join("tool/ext").join(file);
            fs::metadata(path).unwrap().permissions().mode() & 0o111
        };
        assert_ne!(mode("bin/tool"), 0);
        assert_eq!(mode("run"), 0);

        for wrong in ["sha256:00", "md5:00"] {
            release(&fixture, "tool.vsix", |_| json!(wrong));
            let dir = tempfile::tempdir().unwrap();
            let error = install(&fixture, dir.path(), &recipe("tool.vsix")).unwrap_err();
            assert!(error.contains("hecksum"), "{error}");
            assert!(!dir.path().join("tool").exists());
        }
    }

    #[test]
    #[cfg(unix)]
    fn links_out_of_the_archive_are_refused() {
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret"), "").unwrap();
        let link = |target: &Path, refused: bool| {
            let root = tempfile::tempdir().unwrap();
            fs::create_dir(root.path().join("a")).unwrap();
            fs::write(root.path().join("a/b"), "").unwrap();
            std::os::unix::fs::symlink(target, root.path().join("a/link")).unwrap();
            assert_eq!(check_links(root.path()).is_err(), refused, "{target:?}");
        };
        link(Path::new("b"), false);
        link(Path::new("../a/b"), false);
        link(Path::new(".."), false);
        link(Path::new("../.."), true);
        link(outside.path(), true);
        link(Path::new("nowhere"), true);
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("one"), "").unwrap();
        fs::hard_link(root.path().join("one"), root.path().join("two")).unwrap();
        assert_eq!(check_links(root.path()), Ok(()));
        fs::hard_link(outside.path().join("secret"), root.path().join("three")).unwrap();
        assert!(check_links(root.path()).is_err());
    }

    #[test]
    #[cfg(unix)]
    fn an_archive_with_a_way_out_leaves_nothing_behind() {
        let fixture = Fixture::new();
        let source = tempfile::tempdir().unwrap();
        fs::create_dir_all(source.path().join("ext/bin")).unwrap();
        fs::write(source.path().join("ext/bin/tool"), "").unwrap();
        std::os::unix::fs::symlink("/etc", source.path().join("ext/etc")).unwrap();
        let archive = fixture.write("dl/tool.tar", "");
        let mut tar = Command::new("tar");
        tar.arg("-cf").arg(&archive).arg("-C");
        tar.arg(source.path()).arg("ext");
        assert!(tar.status().unwrap().success());
        release(&fixture, "tool.tar", |_| Value::Null);
        let dir = tempfile::tempdir().unwrap();
        let error = install(&fixture, dir.path(), &recipe("tool.tar")).unwrap_err();
        assert_eq!(error, UNSAFE);
        assert!(!dir.path().join("tool").exists());
        assert_eq!(fs::read_dir(dir.path().join(".tmp")).unwrap().count(), 0);
        let error = install(&fixture, dir.path(), &recipe("other-{tag}.tar")).unwrap_err();
        assert!(error.contains("No other-v1.2.tar"), "{error}");
    }
}
