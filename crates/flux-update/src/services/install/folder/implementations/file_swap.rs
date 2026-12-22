use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{fs, io};

use crate::services::install::folder::{EXE, WAIT_PID, log};
use crate::services::install::{Helper, Prepared};

/// Prefixes of the folders an update makes inside Flux's: the new files on their way in, the old
/// ones moved aside (the installer's uninstaller deletes them too).
const NEW_PREFIX: &str = ".flux-new-";

const OLD_PREFIX: &str = ".flux-old-";

/// Swaps the files (see the module) and starts Flux again, as the process `pid` quits.
pub fn install(
    prepared: &Prepared,
    pid: u32,
    relaunch: &[String],
    helper: &Helper,
) -> Result<(), String> {
    let target = &prepared.target;
    log(
        helper,
        &format!(
            "update to Flux {}: installing into {}",
            prepared.version,
            target.display()
        ),
    );
    let swapped = swap(&prepared.app, target, &pid.to_string());
    match &swapped {
        Ok(()) => log(helper, &format!("Flux {} installed", prepared.version)),
        Err(err) => log(
            helper,
            &format!("the update failed, the old Flux stays: {err}"),
        ),
    }
    if helper.relaunch {
        let exe = target.join(EXE);
        // Its working folder is Flux's: the quitting one's may be any (System32, a project's).
        let started = flux_platform::process::spawn_detached(
            Command::new(&exe)
                .args(relaunch)
                .envs(helper.env.iter().map(|(name, value)| (name, value)))
                .env(WAIT_PID, pid.to_string())
                .current_dir(target)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null()),
        );
        match started {
            Ok(child) => log(
                helper,
                &format!("started {} (pid {})", exe.display(), child.id()),
            ),
            Err(err) => log(helper, &format!("{} can't start: {err}", exe.display())),
        }
    } else {
        log(helper, "not starting Flux (FLUX_UPDATE_NO_RELAUNCH)");
    }
    swapped
}

/// Puts the files of `new` into `target`: copied into `target/.flux-new-<tag>`, then each renamed
/// into place, the file it replaces renamed into `target/.flux-old-<tag>`. On a failure every
/// rename is undone and `target` is as it was. Files of `target` the update doesn't have stay.
pub(crate) fn swap(new: &Path, target: &Path, tag: &str) -> Result<(), String> {
    let staging = target.join(format!("{NEW_PREFIX}{tag}"));
    let aside = target.join(format!("{OLD_PREFIX}{tag}"));
    let _ = fs::remove_dir_all(&staging);
    if let Err(err) = copy_dir(new, &staging) {
        let _ = fs::remove_dir_all(&staging);
        return Err(format!("{}: {err}", staging.display()));
    }
    let mut done = Vec::new();
    let result = fs::create_dir_all(&aside).and_then(|()| {
        for entry in fs::read_dir(&staging)? {
            let name = entry?.file_name();
            let place = target.join(&name);
            if place.symlink_metadata().is_ok() {
                rename(&place, &aside.join(&name), &mut done)?;
            }
            rename(&staging.join(&name), &place, &mut done)?;
        }
        Ok(())
    });
    if let Err(err) = result {
        for (from, to) in done.into_iter().rev() {
            let _ = fs::rename(&to, &from);
        }
        let _ = fs::remove_dir_all(&staging);
        let _ = fs::remove_dir(&aside);
        return Err(err.to_string());
    }
    let _ = fs::remove_dir(&staging);
    Ok(())
}

/// A rename, remembered to be undone.
fn rename(from: &Path, to: &Path, done: &mut Vec<(PathBuf, PathBuf)>) -> io::Result<()> {
    fs::rename(from, to)
        .map_err(|err| io::Error::new(err.kind(), format!("{}: {err}", from.display())))?;
    done.push((from.to_path_buf(), to.to_path_buf()));
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            copy_dir(&path, &to.join(entry.file_name()))?;
        } else {
            fs::copy(&path, to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

/// Deletes what updates left in `folder`: the files of the versions before, a staging folder of an
/// update that didn't finish. Returns what couldn't be deleted (a file of a program still running),
/// for the next start.
pub(crate) fn remove_leftovers(folder: &Path) -> Vec<String> {
    let mut failed = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if (name.starts_with(NEW_PREFIX) || name.starts_with(OLD_PREFIX))
            && let Err(err) = fs::remove_dir_all(entry.path())
        {
            failed.push(format!("{}: {err}", entry.path().display()));
        }
    }
    failed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::download::tests::temp_dir;

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn swaps_the_files() {
        let dir = temp_dir("swap");
        let new = dir.join("unpacked");
        let target = dir.join("Flux");
        write(&new.join(EXE), "new exe");
        write(&new.join("LICENSE.txt"), "new licence");
        write(&new.join("resources/a.txt"), "new resource");
        write(&target.join(EXE), "old exe");
        write(&target.join("LICENSE.txt"), "old licence");
        write(&target.join("resources/b.txt"), "old resource");
        write(&target.join("notes.txt"), "the user's");

        swap(&new, &target, "7").unwrap();
        assert_eq!(read(&target.join(EXE)), "new exe");
        assert_eq!(read(&target.join("LICENSE.txt")), "new licence");
        // A folder is replaced whole, the user's file stays.
        assert_eq!(read(&target.join("resources/a.txt")), "new resource");
        assert!(!target.join("resources/b.txt").exists());
        assert_eq!(read(&target.join("notes.txt")), "the user's");
        // The old files aside, the staging folder gone; the unpacked update is left as it was.
        assert_eq!(read(&target.join(".flux-old-7").join(EXE)), "old exe");
        assert!(!target.join(".flux-new-7").exists());
        assert_eq!(read(&new.join(EXE)), "new exe");

        assert!(remove_leftovers(&target).is_empty());
        assert!(!target.join(".flux-old-7").exists());
        assert_eq!(read(&target.join(EXE)), "new exe");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_failed_swap_changes_nothing() {
        let dir = temp_dir("swap-failed");
        let new = dir.join("unpacked");
        let target = dir.join("Flux");
        write(&new.join(EXE), "new exe");
        write(&target.join(EXE), "old exe");
        // The folder for the old files can't be made: a file is in its place.
        write(&target.join(".flux-old-8"), "in the way");

        assert!(swap(&new, &target, "8").is_err());
        assert_eq!(read(&target.join(EXE)), "old exe");
        assert!(!target.join(".flux-new-8").exists());
        // An update with nothing to unpack from fails before touching the folder.
        assert!(swap(&dir.join("missing"), &target, "9").is_err());
        assert_eq!(read(&target.join(EXE)), "old exe");
        assert!(!target.join(".flux-new-9").exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
