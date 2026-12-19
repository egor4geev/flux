//! A link's target checked on disk: a path against the shell's directory, then the project.

use std::path::PathBuf;

use flux_term::LinkTarget;

use crate::terminal::api::TerminalLink;

/// Where a link from the output leads: a URL as it is; a path through `resolve_path` (`None` — it
/// doesn't exist), a directory without its line and column.
pub(in crate::terminal::ui::links) fn resolve(
    target: &LinkTarget,
    resolve_path: impl FnOnce(&str) -> Option<PathBuf>,
) -> Option<TerminalLink> {
    match target {
        LinkTarget::Url(url) => Some(TerminalLink::Url(url.clone())),
        LinkTarget::Path { path, line, column } => {
            let path = resolve_path(path)?;
            Some(if path.is_dir() {
                TerminalLink::Directory(path)
            } else {
                TerminalLink::File {
                    path,
                    line: *line,
                    column: *column,
                }
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_term::GridPoint;

    /// A directory with `src/main.rs` in it, removed at the end of the test.
    struct Sandbox(PathBuf);

    impl Sandbox {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("flux-terminal-links-{name}-{}", std::process::id()));
            std::fs::create_dir_all(dir.join("src")).unwrap();
            std::fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();
            Self(dir)
        }

        fn lookup(&self, path: &str) -> Option<PathBuf> {
            let path = self.0.join(path);
            path.exists().then_some(path)
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    fn path(path: &str, line: Option<u32>, column: Option<u32>) -> LinkTarget {
        LinkTarget::Path {
            path: path.into(),
            line,
            column,
        }
    }

    #[test]
    fn files_keep_their_line_and_column() {
        let sandbox = Sandbox::new("file");
        let link = resolve(&path("src/main.rs", Some(12), Some(5)), |p| {
            sandbox.lookup(p)
        });
        assert_eq!(
            link,
            Some(TerminalLink::File {
                path: sandbox.0.join("src/main.rs"),
                line: Some(12),
                column: Some(5),
            })
        );
    }

    #[test]
    fn directories_and_missing_paths() {
        let sandbox = Sandbox::new("dir");
        assert_eq!(
            resolve(&path("src", Some(3), None), |p| sandbox.lookup(p)),
            Some(TerminalLink::Directory(sandbox.0.join("src")))
        );
        assert_eq!(
            resolve(&path("src/missing.rs", Some(1), None), |p| sandbox
                .lookup(p)),
            None
        );
    }

    /// The way of a ⌘-click without the mouse: a location a program printed, found in the real grid
    /// by the terminal, resolved against the shell's directory.
    #[test]
    #[cfg_attr(
        windows,
        ignore = "ConPTY may put a program's first line below the top row (it clears the screen first)"
    )]
    fn a_location_printed_by_a_program_opens_its_file() {
        let sandbox = Sandbox::new("pty");
        let script = "printf 'error: src/main.rs:12:5: oops'; sleep 2";
        // A POSIX shell: on Windows Git's, found on `PATH` as git is.
        let sh = if cfg!(windows) {
            std::env::var_os("PATH")
                .and_then(|path| flux_platform::process::find_in_path("sh", &path))
                .unwrap_or_else(|| PathBuf::from(r"C:\Program Files\Git\bin\sh.exe"))
        } else {
            PathBuf::from("/bin/sh")
        };
        let options = flux_term::TerminalOptions {
            command: Some((
                sh.to_string_lossy().into_owned(),
                vec!["-c".into(), script.into()],
            )),
            cwd: Some(sandbox.0.clone()),
            ..Default::default()
        };
        let (terminal, _events) = flux_term::Terminal::spawn(options).unwrap();
        // Inside "src/main.rs", which starts after "error: ".
        let point = GridPoint::new(0, 10);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let found = loop {
            if let Some(found) = terminal.link_at(point) {
                break found;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "no link in the output"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        assert_eq!(found.start, GridPoint::new(0, 7));
        assert!(found.end >= GridPoint::new(0, 17), "{found:?}");
        let cwd = Some(sandbox.0.as_path());
        let link = resolve(&found.target, |path| {
            flux_term::paths::resolve(path, cwd, None)
        });
        assert_eq!(
            link,
            Some(TerminalLink::File {
                path: sandbox.0.join("src/main.rs"),
                line: Some(12),
                column: Some(5),
            })
        );
    }

    #[test]
    fn urls_need_no_lookup() {
        let url = "https://example.com/a?b=c".to_string();
        assert_eq!(
            resolve(&LinkTarget::Url(url.clone()), |_| unreachable!()),
            Some(TerminalLink::Url(url))
        );
    }
}
