use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use super::inspection::is_denied;
use crate::project::model::new_project::ProjectFile;
use crate::project::services::new_project::{Destination, Unfinished, WriteError, inspect};

/// Makes `parent/name` with `files` in it and returns its path. An empty folder that is there is
/// taken; anything else in its place is refused.
pub(crate) fn write(
    parent: &Path,
    name: &str,
    files: &[ProjectFile],
) -> Result<PathBuf, WriteError> {
    write_with(parent, name, files, &mut before_file)
}

/// In a scenario the disk is "full" at the file `FLUX_SCENARIO_DISK_FULL` names.
fn before_file(path: &str) -> io::Result<()> {
    #[cfg(feature = "scenario")]
    if std::env::var("FLUX_SCENARIO_DISK_FULL").is_ok_and(|full| full == path) {
        return Err(ErrorKind::StorageFull.into());
    }
    let _ = path;
    Ok(())
}

/// [`write()`] that asks `before` ahead of each file: the tests stop it or change the disk there.
fn write_with(
    parent: &Path,
    name: &str,
    files: &[ProjectFile],
    before: &mut dyn FnMut(&str) -> io::Result<()>,
) -> Result<PathBuf, WriteError> {
    let root = parent.join(name);
    let mut folders = Vec::new();
    match inspect(parent, name) {
        Destination::Empty => {}
        Destination::Free => match fs::create_dir(&root) {
            Ok(()) => folders.push(root.clone()),
            // Somebody made it since: theirs is taken only empty.
            Err(error) if error.kind() == ErrorKind::AlreadyExists => match inspect(parent, name) {
                Destination::Empty => {}
                other => return Err(WriteError::Refused(other)),
            },
            Err(error) if is_denied(&error) => {
                return Err(WriteError::Refused(Destination::Denied));
            }
            Err(error) => return Err(WriteError::Folder(error)),
        },
        other => return Err(WriteError::Refused(other)),
    }
    let mut written = Vec::new();
    for file in files {
        let done = before(&file.path)
            .and_then(|()| make_folders(&root, &file.path, &mut folders))
            .and_then(|path| write_new(path, &file.text, &mut written));
        if let Err(error) = done {
            return Err(WriteError::Unfinished(Unfinished {
                root,
                stopped_at: file.path.clone(),
                error,
                folders,
                files: written,
            }));
        }
    }
    Ok(root)
}

/// The folders on the way to `path`, each a real one: a link put there since would lead the file out
/// of the project. Returns the file's path.
fn make_folders(root: &Path, path: &str, made: &mut Vec<PathBuf>) -> io::Result<PathBuf> {
    let mut at = root.to_path_buf();
    check_folder(&at)?;
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        at.push(part);
        if parts.peek().is_none() {
            break;
        }
        match fs::create_dir(&at) {
            Ok(()) => made.push(at.clone()),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => check_folder(&at)?,
            Err(error) => return Err(error),
        }
    }
    Ok(at)
}

fn check_folder(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path)?.is_dir() {
        true => Ok(()),
        false => Err(ErrorKind::NotADirectory.into()),
    }
}

/// Only a new file: one that is there, or a link, stays as it is.
fn write_new(path: PathBuf, text: &str, written: &mut Vec<(PathBuf, String)>) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    // From here on it is this operation's file, whatever becomes of its text.
    written.push((path, text.to_string()));
    file.write_all(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::project::model::new_project::{plan, presets};
    use crate::project::services::new_project::undo;

    /// A folder of the test's own, gone after it.
    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Folder {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let next = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("flux-new-project-{}-{next}", std::process::id()));
            fs::create_dir(&path).unwrap();
            Folder(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    fn file(path: &str, text: &str) -> ProjectFile {
        ProjectFile {
            path: path.into(),
            text: text.into(),
        }
    }

    fn sample() -> Vec<ProjectFile> {
        vec![
            file("src/main.rs", "fn main() {}\n"),
            file("src/deep/er.rs", "// ё\n"),
            file("Cargo.toml", "[package]\n"),
        ]
    }

    /// Every file under `root` with its text; an empty folder is there with a `/`.
    fn on_disk(root: &Path) -> BTreeMap<String, String> {
        let mut found = BTreeMap::new();
        let mut folders = vec![root.to_path_buf()];
        while let Some(folder) = folders.pop() {
            let entries: Vec<_> = fs::read_dir(&folder).unwrap().map(Result::unwrap).collect();
            let relative = |path: &Path| {
                let path = path.strip_prefix(root).unwrap().to_str().unwrap();
                path.replace('\\', "/")
            };
            if entries.is_empty() && folder != root {
                found.insert(format!("{}/", relative(&folder)), String::new());
            }
            for entry in entries {
                match entry.path().is_dir() {
                    true => folders.push(entry.path()),
                    false => {
                        let text = fs::read_to_string(entry.path()).unwrap();
                        found.insert(relative(&entry.path()), text);
                    }
                }
            }
        }
        found
    }

    fn stopped_at(at: &'static str) -> impl FnMut(&str) -> io::Result<()> {
        move |path| match path == at {
            true => Err(ErrorKind::StorageFull.into()),
            false => Ok(()),
        }
    }

    fn unfinished(result: Result<PathBuf, WriteError>) -> Unfinished {
        match result {
            Err(WriteError::Unfinished(unfinished)) => unfinished,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_disk_has_what_the_preview_showed() {
        let folder = Folder::new();
        for preset in presets() {
            for name in ["atlas", "Мой проект & 'ко'"] {
                let id = preset.identifier.map(|kind| kind.suggest(name));
                let files = plan(preset, name, &id.unwrap_or_default()).unwrap();
                let parent = folder.0.join(&preset.id);
                fs::create_dir_all(&parent).unwrap();
                let root = write(&parent, name, &files).unwrap();
                assert_eq!(root, parent.join(name));
                let shown: BTreeMap<String, String> = files
                    .into_iter()
                    .map(|file| (file.path, file.text))
                    .collect();
                assert_eq!(on_disk(&root), shown, "{}", preset.id);
            }
        }
    }

    /// Every preset as Flux writes it, to build with the real tools before a release:
    /// `FLUX_PRESETS_OUT=<empty folder> cargo test -p flux-app --bins presets_for_a_real_build -- --ignored`.
    #[test]
    #[ignore = "writes the projects to build by hand"]
    fn presets_for_a_real_build() {
        let out = PathBuf::from(std::env::var_os("FLUX_PRESETS_OUT").unwrap());
        for preset in presets() {
            let name = format!("Мой & 'ко' {}", preset.id);
            let id = preset.identifier.map(|kind| kind.suggest(&name));
            let files = plan(preset, &name, &id.unwrap_or_default()).unwrap();
            let parent = out.join(&preset.id);
            fs::create_dir(&parent).unwrap();
            write(&parent, &name, &files).unwrap();
        }
    }

    #[test]
    fn only_an_empty_folder_is_taken() {
        let folder = Folder::new();
        let parent = &folder.0;
        fs::create_dir(parent.join("empty")).unwrap();
        fs::write(parent.join("empty/.DS_Store"), "").unwrap();
        assert_eq!(inspect(parent, "empty"), Destination::Empty);
        write(parent, "empty", &sample()).unwrap();
        // A second press, another Flux: the folder isn't empty any more.
        assert_eq!(inspect(parent, "empty"), Destination::Occupied);
        let again = write(parent, "empty", &sample());
        assert!(matches!(
            again,
            Err(WriteError::Refused(Destination::Occupied))
        ));
        fs::write(parent.join("file"), "mine").unwrap();
        assert_eq!(inspect(parent, "file"), Destination::NotAFolder);
        assert!(write(parent, "file", &sample()).is_err());
        assert_eq!(fs::read_to_string(parent.join("file")).unwrap(), "mine");
        assert_eq!(inspect(&parent.join("gone"), "a"), Destination::NoParent);
        assert_eq!(inspect(&parent.join("file"), "a"), Destination::NoParent);
        assert_eq!(inspect(parent, "new"), Destination::Free);
    }

    #[test]
    fn a_failure_halfway_leaves_what_was_made_until_it_is_undone() {
        let folder = Folder::new();
        let result = write_with(&folder.0, "atlas", &sample(), &mut stopped_at("Cargo.toml"));
        let unfinished = unfinished(result);
        assert_eq!(unfinished.stopped_at, "Cargo.toml");
        assert_eq!(unfinished.error.kind(), ErrorKind::StorageFull);
        assert_eq!(on_disk(&unfinished.root).len(), 2);
        assert_eq!(undo(&unfinished), Vec::<PathBuf>::new());
        assert!(!unfinished.root.exists());
        // The place is free for another try.
        write(&folder.0, "atlas", &sample()).unwrap();
    }

    #[test]
    fn undoing_keeps_what_isnt_ours() {
        let folder = Folder::new();
        let root = folder.0.join("atlas");
        // The folder was there before.
        fs::create_dir(&root).unwrap();
        let result = write_with(&folder.0, "atlas", &sample(), &mut stopped_at("Cargo.toml"));
        let unfinished = unfinished(result);
        fs::write(root.join("src/main.rs"), "changed since").unwrap();
        fs::write(root.join("notes.txt"), "mine").unwrap();
        let left = undo(&unfinished);
        assert_eq!(left, [root.join("src/main.rs"), root.join("src")]);
        let kept = on_disk(&root);
        assert_eq!(kept.len(), 2);
        assert_eq!(kept["src/main.rs"], "changed since");
        assert_eq!(kept["notes.txt"], "mine");
    }

    #[test]
    fn a_file_made_meanwhile_is_not_overwritten() {
        let folder = Folder::new();
        let theirs = folder.0.join("atlas/Cargo.toml");
        let mut race = |path: &str| match path {
            "Cargo.toml" => fs::write(&theirs, "theirs"),
            _ => Ok(()),
        };
        let result = write_with(&folder.0, "atlas", &sample(), &mut race);
        let unfinished = unfinished(result);
        assert_eq!(unfinished.error.kind(), ErrorKind::AlreadyExists);
        assert_eq!(undo(&unfinished), [folder.0.join("atlas")]);
        assert_eq!(fs::read_to_string(&theirs).unwrap(), "theirs");
    }

    #[cfg(unix)]
    #[test]
    fn links_are_not_followed() {
        use std::os::unix::fs::symlink;
        let folder = Folder::new();
        let outside = folder.0.join("outside");
        fs::create_dir(&outside).unwrap();
        symlink(&outside, folder.0.join("link")).unwrap();
        assert_eq!(inspect(&folder.0, "link"), Destination::NotAFolder);
        // A link in the way of a folder, and one in place of a file.
        let root = folder.0.join("atlas");
        let mut to_folder = |path: &str| match path {
            "src/main.rs" => symlink(&outside, root.join("src")),
            _ => Ok(()),
        };
        let result = write_with(&folder.0, "atlas", &sample(), &mut to_folder);
        let stopped = unfinished(result);
        assert_eq!(stopped.error.kind(), ErrorKind::NotADirectory);
        let other = folder.0.join("other");
        let mut to_file = |path: &str| match path {
            "Cargo.toml" => symlink(outside.join("new"), other.join("Cargo.toml")),
            _ => Ok(()),
        };
        unfinished(write_with(&folder.0, "other", &sample(), &mut to_file));
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_without_access_is_told_about() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = Folder::new();
        let mode = |mode| fs::set_permissions(&folder.0, fs::Permissions::from_mode(mode));
        mode(0o500).unwrap();
        let written = write(&folder.0, "atlas", &sample());
        mode(0o000).unwrap();
        let seen = inspect(&folder.0, "atlas");
        mode(0o700).unwrap();
        assert!(matches!(
            written,
            Err(WriteError::Refused(Destination::Denied))
        ));
        assert_eq!(seen, Destination::Denied);
    }
}
