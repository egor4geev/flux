use std::io::{BufRead, Read, Write};

use crate::cli::GitError;
use crate::services::blob::Batch;

/// Asks the batch process for one object: `<oid> <type> <size>\n<content>\n`, or `<name> missing\n`.
pub(in crate::services::blob) fn request(
    batch: &mut Batch,
    object: &str,
) -> Result<Option<Vec<u8>>, GitError> {
    writeln!(batch.stdin, "{object}")?;
    batch.stdin.flush()?;
    let mut header = String::new();
    if batch.stdout.read_line(&mut header)? == 0 {
        return Err(GitError::Io(std::io::Error::other("git cat-file exited")));
    }
    let header = header.trim_end();
    if header.ends_with(" missing") || header.ends_with(" ambiguous") {
        return Ok(None);
    }
    let mut parts = header.rsplitn(3, ' ');
    let size: usize = parts
        .next()
        .and_then(|size| size.parse().ok())
        .ok_or_else(|| GitError::Io(std::io::Error::other(format!("bad header: {header}"))))?;
    let kind = parts.next().unwrap_or("");
    let mut content = vec![0; size];
    batch.stdout.read_exact(&mut content)?;
    let mut newline = [0u8; 1];
    batch.stdout.read_exact(&mut newline)?;
    // A directory or a submodule at that path has no file content.
    Ok((kind == "blob").then_some(content))
}
