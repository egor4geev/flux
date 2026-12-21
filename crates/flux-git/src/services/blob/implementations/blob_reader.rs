use std::io::BufReader;
use std::sync::Mutex;

use crate::cli::GitError;
use crate::repo::Repo;
use crate::services::blob::{Batch, BlobReader, request};

impl BlobReader {
    pub fn new(repo: &Repo) -> Self {
        Self {
            repo: repo.clone(),
            process: Mutex::new(None),
        }
    }

    /// The content of `path` (relative to the working tree, `/`) at `rev` ("HEAD", a commit hash,
    /// "" for the index). `Ok(None)` — no such file there (a new file; no commits yet).
    pub fn read(&self, rev: &str, path: &str) -> Result<Option<Vec<u8>>, GitError> {
        // The batch protocol is line-based: a path with a line break goes by a separate command.
        if path.contains('\n') {
            return self.read_once(rev, path);
        }
        let mut process = self.process.lock().unwrap_or_else(|err| err.into_inner());
        // A process that died (or a broken exchange) is started again once.
        for attempt in 0..2 {
            if process.is_none() {
                *process = Some(self.start()?);
            }
            let batch = process.as_mut().expect("started above");
            match request(batch, &format!("{rev}:{path}")) {
                Ok(content) => return Ok(content),
                Err(err) if attempt == 1 => return Err(err),
                Err(_) => *process = None,
            }
        }
        unreachable!("the loop returns on the second attempt")
    }

    fn start(&self) -> Result<Batch, GitError> {
        let mut child = self
            .repo
            .git()
            .read_only()
            .args(["cat-file", "--batch"])
            .spawn_interactive()?;
        let stdin = child.stdin.take().expect("stdin is piped");
        let stdout = BufReader::new(child.stdout.take().expect("stdout is piped"));
        Ok(Batch {
            child,
            stdin,
            stdout,
        })
    }

    /// One `git cat-file blob <rev>:<path>`.
    fn read_once(&self, rev: &str, path: &str) -> Result<Option<Vec<u8>>, GitError> {
        match self
            .repo
            .git()
            .read_only()
            .args(["cat-file", "blob", &format!("{rev}:{path}")])
            .output()
        {
            Ok(content) => Ok(Some(content)),
            Err(GitError::Failed { .. }) => Ok(None),
            Err(err) => Err(err),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repo::tests::init_repo;
    use crate::services::blob::is_binary;
    use std::fs;

    #[test]
    fn files_are_read_at_head() {
        let dir = tempfile::tempdir().unwrap();
        let root = flux_platform::path_style::canonicalize(dir.path()).unwrap();
        let repo = init_repo(&root);
        let reader = BlobReader::new(&repo);
        // No commits yet: nothing at HEAD.
        assert_eq!(reader.read("HEAD", "a.txt").unwrap(), None);
        fs::write(root.join("a.txt"), "one\ntwo\n").unwrap();
        fs::write(root.join("b.bin"), b"\0\x01").unwrap();
        repo.git().args(["add", "."]).output().unwrap();
        repo.git()
            .args(["commit", "-q", "-m", "first"])
            .output()
            .unwrap();
        fs::write(root.join("a.txt"), "changed\n").unwrap();
        let reader = BlobReader::new(&repo);
        assert_eq!(
            reader.read("HEAD", "a.txt").unwrap().as_deref(),
            Some(&b"one\ntwo\n"[..])
        );
        assert_eq!(reader.read("HEAD", "missing.txt").unwrap(), None);
        let binary = reader.read("HEAD", "b.bin").unwrap().unwrap();
        assert!(is_binary(&binary));
        assert!(!is_binary(b"text"));
        // The same process answers again.
        assert!(reader.read("HEAD", "a.txt").unwrap().is_some());
    }
}
