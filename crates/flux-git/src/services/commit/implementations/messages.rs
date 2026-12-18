use crate::cli::GitError;
use crate::repo::Repo;

/// The message of the last commit (Amend puts it into the message field); `None` before the first
/// commit.
pub fn head_message(repo: &Repo) -> Result<Option<String>, GitError> {
    match repo
        .git()
        .read_only()
        .args(["log", "-1", "--format=%B"])
        .output_string()
    {
        Ok(message) => Ok(Some(message.trim_end().to_string())),
        Err(GitError::Failed { .. }) => Ok(None),
        Err(err) => Err(err),
    }
}

/// Messages of the latest commits, newest first: the commit message history.
pub fn recent_messages(repo: &Repo, limit: usize) -> Result<Vec<String>, GitError> {
    let output = match repo
        .git()
        .read_only()
        .args(["log", &format!("-n{limit}"), "--format=%B%x00"])
        .output_string()
    {
        Ok(output) => output,
        Err(GitError::Failed { .. }) => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    Ok(output
        .split('\0')
        .map(|message| message.trim().to_string())
        .filter(|message| !message.is_empty())
        .collect())
}
