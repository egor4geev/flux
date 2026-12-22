use crate::services::status::{BranchState, ConflictKind, FileStatus, RepoStatus, StatusEntry};

/// Parses `git status --porcelain=v2 -z --branch` output.
pub fn parse(output: &[u8]) -> RepoStatus {
    let mut status = RepoStatus::default();
    let text = String::from_utf8_lossy(output);
    let mut fields = text.split('\0').filter(|field| !field.is_empty());
    while let Some(field) = fields.next() {
        if let Some(header) = field.strip_prefix("# ") {
            parse_header(header, &mut status.branch);
            continue;
        }
        let entry = match field.as_bytes().first() {
            // `1 XY sub mH mI mW hH hI path`
            Some(b'1') => {
                let parts: Vec<&str> = field.splitn(9, ' ').collect();
                (parts.len() == 9).then(|| ordinary(parts[1], parts[8], None))
            }
            // `2 XY sub mH mI mW hH hI Xscore path`, then the original path as the next field.
            Some(b'2') => {
                let parts: Vec<&str> = field.splitn(10, ' ').collect();
                let orig = fields.next().map(str::to_string);
                (parts.len() == 10).then(|| ordinary(parts[1], parts[9], orig))
            }
            // `u XY sub m1 m2 m3 mW h1 h2 h3 path`
            Some(b'u') => {
                let parts: Vec<&str> = field.splitn(11, ' ').collect();
                (parts.len() == 11).then(|| StatusEntry {
                    path: parts[10].to_string(),
                    orig_path: None,
                    status: FileStatus::Conflicted,
                    staged: true,
                    unstaged: true,
                    conflict: ConflictKind::from_xy(parts[1]),
                })
            }
            Some(b'?') => field.get(2..).map(|path| StatusEntry {
                path: path.to_string(),
                orig_path: None,
                status: FileStatus::Untracked,
                staged: false,
                unstaged: true,
                conflict: None,
            }),
            _ => None,
        };
        status.entries.extend(entry);
    }
    status
}

fn parse_header(header: &str, branch: &mut BranchState) {
    let (key, value) = header.split_once(' ').unwrap_or((header, ""));
    match key {
        "branch.oid" if value != "(initial)" => branch.oid = Some(value.to_string()),
        "branch.head" if value != "(detached)" => branch.head = Some(value.to_string()),
        "branch.upstream" => branch.upstream = Some(value.to_string()),
        "branch.ab" => {
            for part in value.split(' ') {
                if let Some(ahead) = part.strip_prefix('+') {
                    branch.ahead = ahead.parse().unwrap_or(0);
                } else if let Some(behind) = part.strip_prefix('-') {
                    branch.behind = behind.parse().unwrap_or(0);
                }
            }
        }
        _ => {}
    }
}

/// A changed tracked file: `xy` is the index (X) and working tree (Y) status letters.
fn ordinary(xy: &str, path: &str, orig_path: Option<String>) -> StatusEntry {
    let mut letters = xy.chars();
    let x = letters.next().unwrap_or('.');
    let y = letters.next().unwrap_or('.');
    let status = match (x, y) {
        ('R', _) => FileStatus::Renamed,
        ('A' | 'C', _) => FileStatus::Added,
        ('D', _) | (_, 'D') => FileStatus::Deleted,
        ('T', _) | (_, 'T') => FileStatus::TypeChanged,
        _ => FileStatus::Modified,
    };
    StatusEntry {
        path: path.to_string(),
        orig_path,
        status,
        staged: x != '.',
        unstaged: y != '.',
        conflict: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn porcelain_v2_is_parsed() {
        let output = [
            "# branch.oid 4d7de13a9f00c0ffee",
            "# branch.head main",
            "# branch.upstream origin/main",
            "# branch.ab +2 -1",
            "1 .M N... 100644 100644 100644 aaa bbb src/main.rs",
            "1 A. N... 000000 100644 100644 000 ccc new file.rs",
            "1 .D N... 100644 100644 000000 ddd ddd gone.rs",
            "2 R. N... 100644 100644 100644 eee eee R100 lib/new.rs",
            "lib/old.rs",
            "u UU N... 100644 100644 100644 100644 f1 f2 f3 conflict.rs",
            "? notes/тест.md",
            "",
        ]
        .join("\0");
        let status = parse(output.as_bytes());
        assert_eq!(status.branch.oid.as_deref(), Some("4d7de13a9f00c0ffee"));
        assert_eq!(status.branch.head.as_deref(), Some("main"));
        assert_eq!(status.branch.upstream.as_deref(), Some("origin/main"));
        assert_eq!((status.branch.ahead, status.branch.behind), (2, 1));
        let summary: Vec<(&str, FileStatus)> = status
            .entries
            .iter()
            .map(|entry| (entry.path.as_str(), entry.status))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("src/main.rs", FileStatus::Modified),
                ("new file.rs", FileStatus::Added),
                ("gone.rs", FileStatus::Deleted),
                ("lib/new.rs", FileStatus::Renamed),
                ("conflict.rs", FileStatus::Conflicted),
                ("notes/тест.md", FileStatus::Untracked),
            ]
        );
        assert_eq!(status.entries[3].orig_path.as_deref(), Some("lib/old.rs"));
        assert_eq!(status.entries[4].conflict, Some(ConflictKind::BothModified));
        assert!(status.entries[0].unstaged && !status.entries[0].staged);
        assert!(status.entries[1].staged && !status.entries[1].unstaged);
    }

    #[test]
    fn detached_head_and_initial_commit() {
        let status = parse(b"# branch.oid (initial)\0# branch.head (detached)\0");
        assert_eq!(status.branch, BranchState::default());
        assert_eq!(status.branch.label(), None);
        let detached = BranchState {
            oid: Some("4d7de13a9f".into()),
            ..Default::default()
        };
        assert_eq!(detached.label().as_deref(), Some("4d7de13"));
    }
}
