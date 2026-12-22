//! Where the transcripts are, and where a message hangs in one.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// The folder of the CLI's transcripts: `$CLAUDE_CONFIG_DIR/projects`, by default
/// `~/.claude/projects`.
pub fn projects_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|dir| !dir.is_empty()) {
        return Some(PathBuf::from(dir).join("projects"));
    }
    let home = flux_platform::paths::home().map(std::ffi::OsString::from)?;
    Some(PathBuf::from(home).join(".claude").join("projects"))
}

/// The folder of a project's transcripts under `projects`.
pub fn project_dir(projects: &Path, root: &Path) -> PathBuf {
    projects.join(project_slug(
        &root.to_string_lossy(),
        flux_platform::PathStyle::NATIVE,
    ))
}

/// The CLI's name for a project's folder: its path with every character other than an ASCII
/// letter or digit replaced by `-` (`/Users/me/my_app` → `-Users-me-my-app`, `C:\Users\me\proj` →
/// `C--Users-me-proj`). On Windows the path is first written as the CLI sees its working folder:
/// without the `\\?\` prefix, the drive letter upper-case (NTFS ignores the case of the folder's
/// name anyway).
pub fn project_slug(root: &str, style: flux_platform::PathStyle) -> String {
    style
        .simplified(root)
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// A session's transcript: `<projects>/<project slug>/<id>.jsonl` (part 10.2).
pub fn transcript_path(root: &Path, session_id: &str) -> Option<PathBuf> {
    Some(project_dir(&projects_dir()?, root).join(format!("{session_id}.jsonl")))
}

/// Where the message `uuid` hangs in a transcript (part 10.2: a message edited and sent again
/// continues from its parent): `Some(Some(parent))` — after the entry `parent`, `Some(None)` —
/// it opens the conversation, `None` — the transcript has no such line (a message that went in
/// while Claude worked becomes an attachment of the turn).
pub fn parent_of(path: &Path, uuid: &str) -> io::Result<Option<Option<String>>> {
    use std::io::BufRead;
    let file = io::BufReader::new(File::open(path)?);
    for line in file.lines() {
        let line = line?;
        // Most lines aren't it: no JSON for them.
        if !line.contains(uuid) {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if value["uuid"].as_str() == Some(uuid) {
            return Ok(Some(value["parentUuid"].as_str().map(str::to_string)));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slug_replaces_everything_but_letters_and_digits() {
        assert_eq!(
            project_dir(
                Path::new("/h/.claude/projects"),
                Path::new("/Users/me/dev/my_app")
            ),
            PathBuf::from("/h/.claude/projects/-Users-me-dev-my-app")
        );
        use flux_platform::PathStyle::{Unix, Windows};
        assert_eq!(
            project_slug("/Users/me/dev/my_app", Unix),
            "-Users-me-dev-my-app"
        );
        assert_eq!(
            project_slug(r"C:\Users\me\proj", Windows),
            "C--Users-me-proj"
        );
        assert_eq!(
            project_slug(r"\\?\C:\Users\me\proj", Windows),
            "C--Users-me-proj"
        );
        assert_eq!(
            project_slug(r"c:\Users\me\my app", Windows),
            "C--Users-me-my-app"
        );
        assert_eq!(project_slug(r"\\srv\share\p", Windows), "--srv-share-p");
    }
}
