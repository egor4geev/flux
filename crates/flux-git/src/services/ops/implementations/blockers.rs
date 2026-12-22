use crate::cli::GitError;
use crate::services::ops::Blocked;

/// Whether an error says that local changes are in the way (checkout, merge, rebase, unstash);
/// `None` — some other failure. git's messages are English (`LANGUAGE=en`, [`crate::cli`]).
pub fn blocked_by(error: &GitError) -> Option<Blocked> {
    let GitError::Failed { message, .. } = error else {
        return None;
    };
    #[derive(PartialEq)]
    enum List {
        Local,
        Untracked,
    }
    let mut blocked = Blocked::default();
    let mut list = None;
    for line in message.lines() {
        // The files of a list are indented with a tab.
        if let Some(path) = line.strip_prefix('\t') {
            match list {
                Some(List::Local) => blocked.local.push(unquote(path.trim_end())),
                Some(List::Untracked) => blocked.untracked.push(unquote(path.trim_end())),
                None => {}
            }
            continue;
        }
        list = None;
        if line.contains("Your local changes to the following files would be overwritten by") {
            list = Some(List::Local);
        } else if line.contains("untracked working tree files would be overwritten by")
            || line.contains("untracked working tree files would be removed by")
        {
            list = Some(List::Untracked);
        } else if line.contains("You have unstaged changes")
            || line.contains("Your index contains uncommitted changes")
            || line.contains("Please commit or stash them")
        {
            blocked.dirty = true;
        } else if let Some(path) = line.strip_suffix(" already exists, no checkout") {
            // An unstash whose untracked files are in the way.
            let path = path.strip_prefix("error: ").unwrap_or(path);
            blocked.untracked.push(unquote(path));
        }
    }
    (blocked != Blocked::default()).then_some(blocked)
}

/// A path as git prints it: as is, or C-quoted ("\"tab\\there\"") when it has special characters.
fn unquote(path: &str) -> String {
    let Some(inner) = path
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    else {
        return path.to_string();
    };
    let mut bytes = Vec::with_capacity(inner.len());
    let mut chars = inner.bytes().peekable();
    while let Some(byte) = chars.next() {
        if byte != b'\\' {
            bytes.push(byte);
            continue;
        }
        match chars.next() {
            Some(b'n') => bytes.push(b'\n'),
            Some(b't') => bytes.push(b'\t'),
            Some(b'r') => bytes.push(b'\r'),
            Some(b'a') => bytes.push(0x07),
            Some(b'b') => bytes.push(0x08),
            Some(b'f') => bytes.push(0x0c),
            Some(b'v') => bytes.push(0x0b),
            Some(digit @ b'0'..=b'7') => {
                let mut value = u32::from(digit - b'0');
                for _ in 0..2 {
                    match chars.peek() {
                        Some(next @ b'0'..=b'7') => {
                            value = value * 8 + u32::from(next - b'0');
                            chars.next();
                        }
                        _ => break,
                    }
                }
                bytes.push(value as u8);
            }
            Some(other) => bytes.push(other),
            None => bytes.push(b'\\'),
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failed(message: &str) -> GitError {
        GitError::Failed {
            command: "git checkout".into(),
            message: message.into(),
        }
    }

    #[test]
    fn local_changes_in_the_way_are_read_from_errors() {
        let checkout = failed(
            "error: Your local changes to the following files would be overwritten by checkout:\n\
             \tsrc/main.rs\n\t\"tab\\there.txt\"\n\t\"\\320\\266.txt\"\n\
             Please commit your changes or stash them before you switch branches.\nAborting",
        );
        assert_eq!(
            blocked_by(&checkout),
            Some(Blocked {
                local: vec!["src/main.rs".into(), "tab\there.txt".into(), "ж.txt".into()],
                ..Default::default()
            })
        );
        let merge = failed(
            "error: Your local changes to the following files would be overwritten by merge:\n\
             \ta.txt\nPlease commit your changes or stash them before you merge.\n\
             error: The following untracked working tree files would be overwritten by merge:\n\
             \tnew.txt\nPlease move or remove them before you merge.\nAborting",
        );
        assert_eq!(
            blocked_by(&merge),
            Some(Blocked {
                local: vec!["a.txt".into()],
                untracked: vec!["new.txt".into()],
                dirty: false,
            })
        );
        let rebase = failed(
            "error: cannot rebase: You have unstaged changes.\nerror: Please commit or stash them.",
        );
        assert!(blocked_by(&rebase).unwrap().dirty);
        let unstash = failed(
            "notes/idea.md already exists, no checkout\nerror: could not restore untracked files from stash",
        );
        assert_eq!(blocked_by(&unstash).unwrap().untracked, ["notes/idea.md"]);
        assert_eq!(blocked_by(&failed("fatal: not a git repository")), None);
        assert_eq!(blocked_by(&GitError::Canceled), None);
    }
}
