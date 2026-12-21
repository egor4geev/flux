use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};

use crate::services::cli::{
    Cancel, GitCommand, GitError, Output, collect, git_binary, new_session,
};

impl GitCommand {
    /// A command that runs in `dir` (a working tree, or a directory inside one).
    pub fn new(dir: &Path) -> Self {
        Self {
            dir: dir.to_path_buf(),
            globals: vec![
                "-c".into(),
                "core.quotepath=false".into(),
                "-c".into(),
                "color.ui=never".into(),
            ],
            args: Vec::new(),
            envs: Vec::new(),
            stdin: None,
            interactive: false,
        }
    }

    pub fn arg(mut self, arg: impl AsRef<OsStr>) -> Self {
        self.args.push(arg.as_ref().to_string_lossy().into_owned());
        self
    }

    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        for arg in args {
            self = self.arg(arg);
        }
        self
    }

    pub fn env(mut self, key: &str, value: impl AsRef<OsStr>) -> Self {
        self.envs
            .push((key.into(), value.as_ref().to_string_lossy().into_owned()));
        self
    }

    /// A command that only reads: no optional locks (`git status` won't refresh the index on disk).
    pub fn read_only(mut self) -> Self {
        self.globals.insert(0, "--no-optional-locks".into());
        self
    }

    /// Paths are taken as they are, not as patterns (`--literal-pathspecs`): a file named `a*b`
    /// or `:x` is just that file.
    pub fn literal_pathspecs(mut self) -> Self {
        self.globals.push("--literal-pathspecs".into());
        self
    }

    /// A command that would open an editor for a message (a merge commit, `rebase --continue`)
    /// takes the prepared message as it is: there is no terminal to edit it in.
    pub fn no_editor(self) -> Self {
        self.env("GIT_EDITOR", "true")
            .env("GIT_SEQUENCE_EDITOR", "true")
            .env("GIT_MERGE_AUTOEDIT", "no")
    }

    /// Bytes for the command's stdin (a commit message with `-F -`, paths, a blob).
    pub fn stdin(mut self, input: impl Into<Vec<u8>>) -> Self {
        self.stdin = Some(input.into());
        self
    }

    /// "git commit": for error messages.
    pub fn display_name(&self) -> String {
        match self.args.first() {
            Some(subcommand) => format!("git {subcommand}"),
            None => "git".into(),
        }
    }

    /// Runs the command and returns its stdout; a non-zero exit is [`GitError::Failed`].
    pub fn output(self) -> Result<Vec<u8>, GitError> {
        self.run(None, |_| {}).map(|output| output.stdout)
    }

    /// The same, as a UTF-8 string (lossy).
    pub fn output_string(self) -> Result<String, GitError> {
        self.output()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Runs the command until it exits or `cancel` is set (then the process is killed and the
    /// result is [`GitError::Canceled`]). `on_stderr` gets stderr as it arrives, in chunks (git
    /// reports progress there: "Writing objects:  45% (9/20)\r").
    pub fn run(
        self,
        cancel: Option<&Cancel>,
        on_stderr: impl FnMut(&[u8]) + Send,
    ) -> Result<Output, GitError> {
        let name = self.display_name();
        let output = self.run_unchecked(cancel, on_stderr)?;
        if output.success {
            Ok(output)
        } else {
            let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
            let stderr = text(&output.stderr);
            let message = if stderr.is_empty() {
                text(&output.stdout)
            } else {
                stderr
            };
            Err(GitError::Failed {
                command: name,
                message,
            })
        }
    }

    /// [`Self::run`] that leaves a non-zero exit to the caller (`Output::success`): push reads
    /// why refs were rejected from its stdout.
    pub fn run_unchecked(
        self,
        cancel: Option<&Cancel>,
        on_stderr: impl FnMut(&[u8]) + Send,
    ) -> Result<Output, GitError> {
        let mut child = self.spawn()?;
        match collect(&mut child, cancel, on_stderr) {
            Ok(output) => Ok(output),
            Err(err) => {
                child.kill().ok();
                child.wait().ok();
                Err(err)
            }
        }
    }

    /// Starts the process with pipes for stdin (if there is input), stdout and stderr; the input is
    /// written by a separate thread so that a large stdout can't deadlock against it.
    pub fn spawn(self) -> Result<Child, GitError> {
        let binary = git_binary().ok_or(GitError::NotInstalled)?;
        let mut command = Command::new(binary);
        command
            .arg("-C")
            .arg(&self.dir)
            .args(&self.globals)
            .args(&self.args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_PAGER", "cat")
            .env("PAGER", "cat")
            // English messages whatever the locale: the errors Flux recognizes are matched by
            // their words (gettext's LANGUAGE wins over LANG / LC_ALL, unless the locale is C,
            // which is English anyway).
            .env("LANGUAGE", "en")
            .stdin(if self.stdin.is_some() || self.interactive {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(if self.interactive {
                Stdio::null()
            } else {
                Stdio::piped()
            });
        for (key, value) in &self.envs {
            command.env(key, value);
        }
        new_session(&mut command);
        let mut child = command.spawn().map_err(|err| match err.kind() {
            io::ErrorKind::NotFound => GitError::NotInstalled,
            _ => GitError::Io(err),
        })?;
        if let Some(input) = self.stdin {
            let mut stdin = child.stdin.take().expect("stdin is piped");
            std::thread::spawn(move || {
                stdin.write_all(&input).ok();
            });
        }
        Ok(child)
    }
}

impl GitCommand {
    /// Starts a long-lived process to talk to (`git cat-file --batch`): the caller owns its stdin
    /// and stdout; stderr is dropped, so that nobody has to drain it.
    pub fn spawn_interactive(mut self) -> Result<Child, GitError> {
        self.interactive = true;
        self.stdin = None;
        self.spawn()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_runs_and_reports_failures() {
        let dir = tempfile::tempdir().unwrap();
        let version = GitCommand::new(dir.path())
            .arg("--version")
            .output_string()
            .unwrap();
        assert!(version.starts_with("git version"), "{version}");
        let error = GitCommand::new(dir.path())
            .args(["rev-parse", "HEAD"])
            .output()
            .unwrap_err();
        assert!(matches!(error, GitError::Failed { .. }), "{error:?}");
    }

    #[test]
    fn git_speaks_english() {
        let dir = tempfile::tempdir().unwrap();
        // An alias runs a shell with git's environment.
        let language = GitCommand::new(dir.path())
            .args(["-c", "alias.lang=!printf %s \"$LANGUAGE\"", "lang"])
            .output_string()
            .unwrap();
        assert_eq!(language, "en");
    }

    #[test]
    fn a_canceled_command_stops() {
        let dir = tempfile::tempdir().unwrap();
        let cancel = Cancel::new();
        cancel.cancel();
        // `git hash-object --stdin` waits for input that never ends: only cancellation stops it.
        let mut command = GitCommand::new(dir.path()).args(["hash-object", "--stdin"]);
        command.stdin = None;
        let result = command.run(Some(&cancel), |_| {});
        assert!(matches!(result, Err(GitError::Canceled)), "{result:?}");
    }
}
