use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use flux_platform::process::Background;

use crate::services::install::{WINDOWS, last_line};

/// Unpacks an archive into `into` by its name: tarballs, zip, a single gzipped file, or a plain file
/// (copied as is).
pub(in crate::services::install) fn unpack(archive: &Path, into: &Path) -> Result<(), String> {
    fs::create_dir_all(into).map_err(|err| err.to_string())?;
    let name = archive
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let tool_failed = |tool: &str, output: std::process::Output| {
        let message = last_line(&String::from_utf8_lossy(&output.stderr));
        Err(format!("{tool} failed: {message}"))
    };
    let tarball = [".tar.gz", ".tgz", ".tar.xz", ".txz", ".tar.bz2", ".tar"]
        .iter()
        .any(|ext| name.ends_with(ext));
    // Windows' own `tar` (10 and later) reads zips too; it has no `unzip` and no `gunzip`.
    if tarball || (WINDOWS && name.ends_with(".zip")) {
        let output = Command::new("tar")
            .background()
            .arg("-xf")
            .arg(archive)
            .arg("-C")
            .arg(into)
            .output()
            .map_err(|err| err.to_string())?;
        return match output.status.success() {
            true => Ok(()),
            false => tool_failed("tar", output),
        };
    }
    if name.ends_with(".zip") {
        let output = Command::new("unzip")
            .background()
            .arg("-q")
            .arg(archive)
            .arg("-d")
            .arg(into)
            .output()
            .map_err(|err| err.to_string())?;
        return match output.status.success() {
            true => Ok(()),
            false => tool_failed("unzip", output),
        };
    }
    if let Some(stem) = name.strip_suffix(".gz") {
        let target = fs::File::create(into.join(stem)).map_err(|err| err.to_string())?;
        let output = Command::new("gunzip")
            .background()
            .arg("-c")
            .arg(archive)
            .stdout(target)
            .stderr(Stdio::piped())
            .output()
            .map_err(|err| err.to_string())?;
        return match output.status.success() {
            true => Ok(()),
            false => tool_failed("gunzip", output),
        };
    }
    fs::copy(archive, into.join(&name))
        .map(|_| ())
        .map_err(|err| err.to_string())
}

/// The file named `bin` anywhere under `dir`; otherwise the only file there (a single binary
/// downloaded as `taplo-darwin-aarch64.gz` or `marksman-macos`).
pub(in crate::services::install) fn find_binary(dir: &Path, bin: &str) -> Option<PathBuf> {
    let mut files = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        for entry in fs::read_dir(&current).ok()?.flatten() {
            let path = entry.path();
            let file_type = entry.file_type().ok()?;
            if file_type.is_dir() {
                stack.push(path);
            } else if file_type.is_file() {
                if path.file_name().is_some_and(|name| name == bin) {
                    return Some(path);
                }
                files.push(path);
            }
        }
    }
    (files.len() == 1).then(|| files.remove(0))
}

pub(in crate::services::install) fn make_executable(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(|err| err.to_string())
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binaries_are_found_by_name_or_as_the_only_file() {
        let root = tempfile::tempdir().unwrap();
        let nested = root.path().join("ruff-aarch64-apple-darwin");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("ruff"), "x").unwrap();
        fs::write(nested.join("README"), "x").unwrap();
        assert_eq!(find_binary(root.path(), "ruff"), Some(nested.join("ruff")));

        let single = tempfile::tempdir().unwrap();
        fs::write(single.path().join("marksman-macos"), "x").unwrap();
        assert_eq!(
            find_binary(single.path(), "marksman"),
            Some(single.path().join("marksman-macos"))
        );
        fs::write(single.path().join("other"), "x").unwrap();
        assert_eq!(find_binary(single.path(), "marksman"), None);
    }
}
