#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::process::Command;

#[cfg(unix)]
use crate::services::install::make_executable;
use crate::services::install::{Fixture, Sources};

impl Fixture {
    pub(in crate::services::install) fn new() -> Self {
        Self {
            root: tempfile::tempdir().unwrap(),
        }
    }

    pub(in crate::services::install) fn url(&self, relative: &str) -> String {
        format!("file://{}/{relative}", self.root.path().display())
    }

    pub(in crate::services::install) fn sources(&self) -> Sources {
        Sources {
            github_api: self.url("api"),
            github: self.url("github"),
            node_dist: self.url("node"),
            pypi: self.url("pypi"),
        }
    }

    // The fixtures of macOS releases only.
    #[cfg(unix)]
    pub(in crate::services::install) fn write(
        &self,
        relative: &str,
        contents: impl AsRef<[u8]>,
    ) -> PathBuf {
        let path = self.root.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, contents).unwrap();
        path
    }

    /// A tarball at `relative` with `entries` (path, contents, executable).
    #[cfg(unix)]
    pub(in crate::services::install) fn tarball(
        &self,
        relative: &str,
        entries: &[(&str, &str)],
    ) -> PathBuf {
        let source = tempfile::tempdir().unwrap();
        for (path, contents) in entries {
            let file = source.path().join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, contents).unwrap();
            make_executable(&file).unwrap();
        }
        let archive = self.root.path().join(relative);
        fs::create_dir_all(archive.parent().unwrap()).unwrap();
        let status = Command::new("tar")
            .arg("-czf")
            .arg(&archive)
            .arg("-C")
            .arg(source.path())
            .arg(".")
            .status()
            .unwrap();
        assert!(status.success());
        archive
    }

    /// A zip at `relative` with `entries` (path, contents), written without execute bits so tests
    /// verify the installer marks the binary executable.
    #[cfg(unix)]
    pub(in crate::services::install) fn zip(
        &self,
        relative: &str,
        entries: &[(&str, &str)],
    ) -> PathBuf {
        let source = tempfile::tempdir().unwrap();
        for (path, contents) in entries {
            let file = source.path().join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, contents).unwrap();
        }
        let archive = self.root.path().join(relative);
        fs::create_dir_all(archive.parent().unwrap()).unwrap();
        let status = Command::new("zip")
            .arg("-qr")
            .arg(&archive)
            .arg(".")
            .current_dir(source.path())
            .status()
            .unwrap();
        assert!(status.success());
        archive
    }
}
