use std::path::{Path, PathBuf};

use crate::api::CannotInstall;
use crate::services::install::folder;

/// The `Flux.app` this process runs from (Windows: the folder of `Flux.exe`).
pub fn current_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    if cfg!(windows) {
        folder::folder_of(&exe)
    } else {
        bundle_of(&exe)
    }
}

/// The `*.app` whose `Contents/MacOS` holds `exe`.
fn bundle_of(exe: &Path) -> Option<PathBuf> {
    exe.ancestors()
        .skip(1)
        .find(|dir| {
            dir.extension().is_some_and(|ext| ext == "app")
                && exe.starts_with(dir.join("Contents/MacOS"))
        })
        .map(Path::to_path_buf)
}

/// Whether Flux can replace its bundle with an update.
pub fn can_install() -> Result<PathBuf, CannotInstall> {
    let bundle = current_bundle().ok_or(CannotInstall::NotBundled)?;
    check_installable(&bundle)?;
    Ok(bundle)
}

/// Whether `bundle` can be swapped: not translocated, not on a read-only volume, its folder and
/// itself writable (moving a folder elsewhere rewrites its `..`).
pub fn check_installable(bundle: &Path) -> Result<(), CannotInstall> {
    // Windows: the folder takes the new files in, it isn't moved itself.
    if cfg!(windows) {
        return if writable(bundle) {
            Ok(())
        } else {
            Err(CannotInstall::ReadOnly(bundle.to_path_buf()))
        };
    }
    if bundle.to_string_lossy().contains("/AppTranslocation/") || read_only_volume(bundle) {
        return Err(CannotInstall::Translocated);
    }
    let parent = bundle.parent().unwrap_or(Path::new("/"));
    if !writable(parent) || !writable(bundle) {
        return Err(CannotInstall::ReadOnly(parent.to_path_buf()));
    }
    Ok(())
}

#[cfg(unix)]
fn c_path(path: &Path) -> Option<std::ffi::CString> {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::CString::new(path.as_os_str().as_bytes()).ok()
}

#[cfg(unix)]
fn writable(path: &Path) -> bool {
    c_path(path).is_some_and(|path| unsafe { libc::access(path.as_ptr(), libc::W_OK) } == 0)
}

/// Windows: a folder's read-only attribute means nothing (`Program Files` has none, and only an
/// administrator writes there), so a folder is tried with a file.
#[cfg(not(unix))]
fn writable(path: &Path) -> bool {
    if path.is_dir() {
        let probe = path.join(format!(".flux-write-test-{}", std::process::id()));
        let created = std::fs::File::create(&probe).is_ok();
        let _ = std::fs::remove_file(&probe);
        return created;
    }
    std::fs::metadata(path).is_ok_and(|meta| !meta.permissions().readonly())
}

#[cfg(target_os = "macos")]
fn read_only_volume(path: &Path) -> bool {
    let Some(path) = c_path(path) else {
        return false;
    };
    let mut stats: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(path.as_ptr(), &mut stats) } != 0 {
        return false;
    }
    stats.f_flags & libc::MNT_RDONLY as u32 != 0
}

#[cfg(not(target_os = "macos"))]
fn read_only_volume(_path: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::download::tests::temp_dir;

    #[test]
    fn bundles() {
        assert_eq!(
            bundle_of(Path::new("/Applications/Flux.app/Contents/MacOS/flux")),
            Some(PathBuf::from("/Applications/Flux.app"))
        );
        assert_eq!(
            bundle_of(Path::new("/Users/me/flux/target/debug/flux")),
            None
        );
        assert_eq!(
            bundle_of(Path::new("/x/Flux.app/Contents/Resources/helper")),
            None
        );
        // The test binary itself isn't in a bundle.
        assert_eq!(can_install(), Err(CannotInstall::NotBundled));
    }

    #[test]
    fn installable() {
        let dir = temp_dir("installable");
        let app = dir.join("Flux.app");
        std::fs::create_dir_all(&app).unwrap();
        assert_eq!(check_installable(&app), Ok(()));
        // Windows: only whether the folder can be written to.
        if cfg!(windows) {
            assert!(matches!(
                check_installable(&dir.join("missing")),
                Err(CannotInstall::ReadOnly(_))
            ));
            return;
        }
        assert_eq!(
            check_installable(Path::new(
                "/private/var/folders/x/AppTranslocation/ABC/d/Flux.app"
            )),
            Err(CannotInstall::Translocated)
        );
        assert!(matches!(
            check_installable(Path::new("/System/Applications/Flux.app")),
            Err(CannotInstall::ReadOnly(_) | CannotInstall::Translocated)
        ));
    }
}
