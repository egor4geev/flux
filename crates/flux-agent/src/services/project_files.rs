//! Paths supplied by agent events must stay inside the project, even for missing files.

use std::path::{Component, Path, PathBuf};

/// Resolve relative paths against the session root. Reject traversal and links, including
/// dangling links in deleted paths. Repeat this check immediately before a restore.
pub fn project_file(root: &Path, path: &Path) -> Option<PathBuf> {
    if !root.is_absolute() || !root.is_dir() {
        return None;
    }
    let relative = if path.is_absolute() {
        path.strip_prefix(root).ok().or_else(|| {
            path.strip_prefix(flux_platform::path_style::canonicalize(root).ok()?)
                .ok()
        })?
    } else {
        path
    };
    let mut resolved = root.to_path_buf();
    for component in relative.components() {
        let name = match component {
            Component::CurDir => continue,
            Component::Normal(name) => name,
            _ => return None,
        };
        let text = name.to_str()?;
        if text.eq_ignore_ascii_case(".git")
            || cfg!(windows) && (text.contains(':') || text.ends_with(['.', ' ']))
        {
            return None;
        }
        resolved.push(name);
        match resolved.symlink_metadata() {
            Ok(meta) => {
                if !meta.is_dir() && !meta.is_file() {
                    return None;
                }
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    // Directory junctions and other reparse points can redirect a path too.
                    if meta.file_attributes() & 0x400 != 0 {
                        return None;
                    }
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return None,
        }
    }
    (resolved != root && !resolved.is_dir()).then_some(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_escape_and_metadata_but_accepts_missing_project_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for path in [
            ".",
            "../file",
            "src/../../file",
            ".git/config",
            "sub/.GIT/index",
        ] {
            assert!(project_file(root, Path::new(path)).is_none());
        }
        assert_eq!(
            project_file(root, Path::new("./a/b")),
            Some(root.join("a/b"))
        );
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("..", root.join("link")).unwrap();
            assert!(project_file(root, &root.join("link/file")).is_none());
            std::os::unix::fs::symlink("missing", root.join("broken")).unwrap();
            assert!(project_file(root, &root.join("broken")).is_none());
        }
    }
}
