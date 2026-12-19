use crate::services::log::LogCommit;

const RECORD: char = '\x1e';

const FIELD: char = '\x1f';

/// The records of `LOG_FORMAT` output: the commit's fields and what follows them (a name-status
/// list after NUL, a patch after a newline).
pub(in crate::services::log) fn records(output: &str) -> impl Iterator<Item = (&str, &str)> {
    output
        .split(RECORD)
        .filter(|record| !record.is_empty())
        .map(|record| {
            let end = record.find(['\0', '\n']).unwrap_or(record.len());
            (&record[..end], &record[end..])
        })
}

/// A commit from the fields of `LOG_FORMAT`.
pub(in crate::services::log) fn parse_commit(header: &str) -> Option<LogCommit> {
    let fields: Vec<&str> = header.split(FIELD).collect();
    let [
        oid,
        parents,
        summary,
        author,
        author_email,
        author_time,
        committer,
        commit_time,
    ] = fields[..]
    else {
        return None;
    };
    if oid.is_empty() {
        return None;
    }
    Some(LogCommit {
        oid: oid.to_string(),
        parents: parents.split_whitespace().map(str::to_string).collect(),
        summary: summary.to_string(),
        author: author.to_string(),
        author_email: author_email.to_string(),
        author_time: author_time.trim().parse().unwrap_or(0),
        committer: committer.to_string(),
        commit_time: commit_time.trim().parse().unwrap_or(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_parse() {
        let output = "\x1eaaa\x1fbbb ccc\x1fSubject\x1fAnn\x1fann@x\x1f100\x1fCom\x1f200\n\
                      \x1eddd\x1f\x1fRoot\x1fAnn\x1fann@x\x1f1\x1fCom\x1f2\n";
        let commits: Vec<LogCommit> = records(output)
            .filter_map(|(header, _)| parse_commit(header))
            .collect();
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].parents, ["bbb", "ccc"]);
        assert_eq!(commits[0].author_time, 100);
        assert_eq!(commits[0].commit_time, 200);
        assert_eq!(commits[0].committer, "Com");
        assert!(commits[1].parents.is_empty());
        assert_eq!(commits[1].short(), "ddd");
    }
}
