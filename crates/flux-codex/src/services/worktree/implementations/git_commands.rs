//! The git commands a snapshot runs, and their output read.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use flux_platform::process::Background as _;

/// Larger files aren't kept for rollback.
const MAX_FILE_BYTES: usize = 2 * 1024 * 1024;

/// Text that can be written back: UTF-8 and not too large.
pub(in crate::services::worktree) fn text(bytes: Vec<u8>) -> Option<String> {
    (bytes.len() <= MAX_FILE_BYTES)
        .then(|| String::from_utf8(bytes).ok())
        .flatten()
}

/// `git diff-tree -z --name-status`: `M\0path\0A\0path\0…`.
pub(in crate::services::worktree) fn parse_name_status(listed: &[u8]) -> Vec<(char, String)> {
    let mut fields = listed
        .split(|byte| *byte == 0)
        .map(|field| String::from_utf8_lossy(field).into_owned());
    let mut entries = Vec::new();
    while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
        let Some(kind) = status.chars().next() else {
            break;
        };
        entries.push((kind, path));
    }
    entries
}

/// Runs git in `dir` and returns its stdout when it succeeds before `deadline`. No prompts, no
/// background helpers (an fsmonitor daemon would outlive Flux), no automatic maintenance.
pub(in crate::services::worktree) fn git_output(
    dir: &Path,
    args: &[&str],
    env: &[(&str, &std::ffi::OsStr)],
    deadline: Instant,
) -> Option<Vec<u8>> {
    let mut command = Command::new("git");
    command
        .args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.untrackedCache=false",
            "-c",
            "gc.auto=0",
            "-c",
            "maintenance.auto=false",
        ])
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for (key, value) in env {
        command.env(key, value);
    }
    command.background();
    let mut child = command.spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    // Read on a thread: a large listing must not fill the pipe while we wait for the exit.
    let reader = thread::spawn(move || {
        let mut out = Vec::new();
        let _ = stdout.read_to_end(&mut out);
        out
    });
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let out = reader.join().ok()?;
                return status.success().then_some(out);
            }
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_status_lists_are_read_in_pairs() {
        assert_eq!(
            parse_name_status(b"M\0a b.txt\0A\0dir/new.txt\0D\0gone\0"),
            vec![
                ('M', "a b.txt".to_string()),
                ('A', "dir/new.txt".to_string()),
                ('D', "gone".to_string()),
            ]
        );
        assert!(parse_name_status(b"").is_empty());
    }
}
