#[cfg(test)]
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use notify::{EventKind, RecursiveMode, Watcher as _};

use crate::services::watch::{FsChange, RootPaths, Watcher};

impl Watcher {
    /// Watches `root` recursively. `on_change` is called from the watcher thread for every OS event
    /// (often several per millisecond), so the receiver must coalesce the calls.
    pub fn new(root: &Path, on_change: impl Fn(FsChange) + Send + 'static) -> io::Result<Self> {
        let paths = RootPaths::new(root);
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                let change = match event {
                    Ok(event) if event.need_rescan() => FsChange::Rescan,
                    Ok(event) if matches!(event.kind, EventKind::Access(_)) => return,
                    Ok(event) => {
                        let changed: Vec<PathBuf> = event
                            .paths
                            .iter()
                            .filter_map(|path| paths.project_path(path))
                            .collect();
                        if changed.is_empty() {
                            return;
                        }
                        FsChange::Paths(changed)
                    }
                    Err(_) => FsChange::Rescan,
                };
                on_change(change);
            })
            .map_err(io::Error::other)?;
        watcher
            .watch(root, RecursiveMode::Recursive)
            .map_err(io::Error::other)?;
        Ok(Self { _watcher: watcher })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    /// Waits until all of `expected` are among the received paths (for at most 5 s).
    fn wait_for(events: &mpsc::Receiver<FsChange>, seen: &mut Vec<PathBuf>, expected: &[&Path]) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !expected.iter().all(|path| seen.iter().any(|p| p == path)) {
            let left = deadline.saturating_duration_since(Instant::now());
            match events.recv_timeout(left) {
                Ok(FsChange::Paths(paths)) => seen.extend(paths),
                Ok(FsChange::Rescan) => {}
                Err(_) => panic!("no events for {expected:?}; got {seen:?}"),
            }
        }
    }

    #[test]
    fn changes_on_disk_are_reported_under_the_given_root() {
        // The temporary directory is `/var/folders/…`, while FSEvents reports `/private/var/…`.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        fs::create_dir(root.join(".git")).unwrap();
        let (sender, events) = mpsc::channel();
        let _watcher = Watcher::new(&root, move |change| {
            sender.send(change).ok();
        })
        .unwrap();
        // The FSEvents event stream doesn't start instantly.
        std::thread::sleep(Duration::from_millis(300));

        let mut seen = Vec::new();
        let created = root.join("new.rs");
        fs::write(&created, "x").unwrap();
        wait_for(&events, &mut seen, &[&created]);

        let renamed = root.join("renamed.rs");
        fs::rename(&created, &renamed).unwrap();
        wait_for(&events, &mut seen, &[&renamed]);

        fs::create_dir(root.join("sub")).unwrap();
        let nested = root.join("sub/deep.txt");
        fs::write(&nested, "y").unwrap();
        fs::write(root.join(".git/index"), "z").unwrap();
        let gitignore = root.join(".gitignore");
        fs::write(&gitignore, "*.log\n").unwrap();
        wait_for(&events, &mut seen, &[&nested, &gitignore]);

        fs::remove_file(&renamed).unwrap();
        seen.retain(|path| path != &renamed);
        wait_for(&events, &mut seen, &[&renamed]);

        assert!(seen.iter().all(|path| path.starts_with(&root)), "{seen:?}");
        assert!(
            !seen.iter().any(|path| path.iter().any(|c| c == ".git")),
            "{seen:?}"
        );
    }
}
