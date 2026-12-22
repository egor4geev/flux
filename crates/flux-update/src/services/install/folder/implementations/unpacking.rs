use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::services::install::bundle::run;
use crate::services::install::{Prepared, current_bundle};

/// The program in Flux's folder, as the zip and the installer name it — cargo's own build is
/// `flux.exe`, which isn't updated over the air.
pub const EXE: &str = "Flux.exe";

/// The folder of Flux's files when `exe` is `Flux.exe`.
pub fn folder_of(exe: &Path) -> Option<PathBuf> {
    (exe.file_name()? == EXE)
        .then(|| exe.parent().map(Path::to_path_buf))
        .flatten()
}

/// Unpacks the archive next to it and checks it holds `Flux.exe`. Blocks.
pub fn prepare(archive: &Path, version: &crate::Version) -> Result<Prepared, String> {
    let dir = archive
        .parent()
        .ok_or_else(|| format!("{}: no folder", archive.display()))?
        .join("unpacked");
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    }
    fs::create_dir_all(&dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    run(
        flux_platform::process::Background::background(&mut Command::new(tar()))
            .arg("-xf")
            .arg(archive)
            .arg("-C")
            .arg(&dir),
    )
    .map_err(|err| format!("The update couldn't be unpacked: {err}"))?;
    if !dir.join(EXE).is_file() {
        return Err(format!("The update holds no {EXE}"));
    }
    let target = current_bundle().unwrap_or_else(|| {
        flux_platform::paths::home()
            .unwrap_or_default()
            .join("AppData")
            .join("Local")
            .join("Programs")
            .join("Flux")
    });
    Ok(Prepared {
        app: dir,
        target,
        version: version.clone(),
    })
}

/// Windows' `tar.exe` (bsdtar, since Windows 10 1803): it unpacks zips.
fn tar() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(|root| PathBuf::from(root).join("System32").join("tar.exe"))
        .unwrap_or_else(|| PathBuf::from("tar.exe"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders() {
        assert_eq!(
            folder_of(Path::new("/Users/me/AppData/Local/Programs/Flux/Flux.exe")),
            Some(PathBuf::from("/Users/me/AppData/Local/Programs/Flux"))
        );
        // cargo's build.
        assert_eq!(folder_of(Path::new("/x/target/release/flux.exe")), None);
        assert_eq!(folder_of(Path::new("/x/Flux/other.exe")), None);
    }
}
