use crate::services::status::{FileChange, FileStatus};

/// Parses `--name-status -z` output (`git diff`, `git diff-tree`): a status letter (with a score
/// for renames and copies), then the path — two paths, old then new, for a rename or a copy.
pub(crate) fn parse_name_status(output: &str) -> Vec<FileChange> {
    let mut files = Vec::new();
    let mut fields = output.split('\0').filter(|field| !field.is_empty());
    while let Some(code) = fields.next() {
        let letter = code.trim().as_bytes().first().copied();
        let status = match letter {
            Some(b'A' | b'C') => FileStatus::Added,
            Some(b'D') => FileStatus::Deleted,
            Some(b'R') => FileStatus::Renamed,
            Some(b'T') => FileStatus::TypeChanged,
            Some(b'U') => FileStatus::Conflicted,
            _ => FileStatus::Modified,
        };
        let orig_path = match letter {
            Some(b'R' | b'C') => fields.next().map(str::to_string),
            _ => None,
        };
        if let Some(path) = fields.next() {
            files.push(FileChange {
                status,
                path: path.to_string(),
                orig_path,
            });
        }
    }
    files
}
