use flux_git::GitError;

use crate::model::failures::GitFailure;
use flux_base::i18n::{tr, trf};

/// git's and ssh's words for each failure, looked for in this order: ssh ends every failure with "Could not read from
/// remote repository … correct access rights", so that says nothing by itself.
const WORDS: &[(GitFailure, &[&str])] = &[
    (
        GitFailure::HostUnknown,
        &[
            "Host key verification failed",
            "REMOTE HOST IDENTIFICATION HAS CHANGED",
        ],
    ),
    (
        GitFailure::NoConnection,
        &[
            "Could not resolve host",
            "Name or service not known",
            "Temporary failure in name resolution",
            "Connection refused",
            "Connection timed out",
            "Operation timed out",
            "Connection reset",
            "Connection closed",
            "Network is unreachable",
            "No route to host",
            "Failed to connect to",
            "Couldn't connect to server",
            "Could not connect to server",
            "Network is down",
            "unable to connect to",
            "Resolving timed out",
        ],
    ),
    (
        GitFailure::KeyRefused,
        &[
            "Permission denied (publickey",
            "Permission denied (password",
            "Permission denied (keyboard-interactive",
            "Too many authentication failures",
            "no mutual signature algorithm",
        ],
    ),
    (
        GitFailure::LoginRefused,
        &[
            "Authentication failed",
            "could not read Username",
            "could not read Password",
            "Invalid username or",
            "terminal prompts disabled",
            "The requested URL returned error: 401",
        ],
    ),
    (
        GitFailure::Forbidden,
        &[
            "The requested URL returned error: 403",
            "Write access to repository not granted",
            "ERROR: Permission to ",
            "remote: Permission to ",
            "insufficient permission",
            "You are not allowed to push",
        ],
    ),
    (
        GitFailure::NoRepository,
        &[
            "does not appear to be a git repository",
            "Repository not found",
            "The requested URL returned error: 404",
            "The project you were looking for could not be found",
            "' not found",
        ],
    ),
    (
        GitFailure::Diverged,
        &["Not possible to fast-forward", "can't be fast-forwarded"],
    ),
];

impl GitFailure {
    /// What stopped the operation that ended with `error`.
    pub(crate) fn of(error: &GitError) -> Self {
        let text = error.details().unwrap_or_default();
        WORDS
            .iter()
            .find(|(_, words)| words.iter().any(|word| text.contains(word)))
            .map_or(Self::Other, |(failure, _)| *failure)
    }

    /// The dialog's title; `remote` — the server's name in the repository, `failed` — what to say of a failure of no
    /// known kind ("Push failed").
    pub(crate) fn title(self, remote: Option<&str>, failed: &str) -> String {
        match (self, remote) {
            (Self::NoConnection, Some(remote)) => trf("No connection to {0}", &[&remote]),
            (Self::NoConnection, None) => tr("No connection to the server").into(),
            (Self::Diverged | Self::Other, _) => failed.to_string(),
            (_, Some(remote)) => trf("No access to {0}", &[&remote]),
            (_, None) => tr("No access to the server").into(),
        }
    }

    /// One plain sentence about it.
    pub(crate) fn sentence(self) -> &'static str {
        match self {
            Self::KeyRefused => tr("The server didn’t accept this computer’s key."),
            Self::HostUnknown => {
                tr("This computer doesn’t know the server’s key: connect to it once in a terminal.")
            }
            Self::LoginRefused => tr("The server didn’t accept the login or the token."),
            Self::Forbidden => tr("Your account isn’t allowed to do this."),
            Self::NoRepository => tr("There is no repository at this address."),
            Self::NoConnection => tr("Check the network and try again."),
            Self::Diverged => {
                tr("The branch has commits of its own: it can’t simply move forward.")
            }
            Self::Other => tr("Git couldn’t finish the operation."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How ssh ends whatever happened.
    const SSH_TAIL: &str = "fatal: Could not read from remote repository.\n\nPlease make sure you have the correct access rights\nand the repository exists.";

    fn failure(message: &str) -> GitFailure {
        GitFailure::of(&GitError::Failed {
            command: "git push".into(),
            message: message.into(),
        })
    }

    #[test]
    fn ssh_failures_are_told_apart() {
        let ssh = |line: &str| failure(&format!("{line}\n{SSH_TAIL}"));
        assert_eq!(
            ssh("ssh: connect to host 127.0.0.1 port 1: Connection refused"),
            GitFailure::NoConnection
        );
        assert_eq!(
            ssh(
                "ssh: Could not resolve hostname nohost.invalid: nodename nor servname provided, or not known"
            ),
            GitFailure::NoConnection
        );
        assert_eq!(
            ssh("ssh: connect to host github.com port 22: Operation timed out"),
            GitFailure::NoConnection
        );
        assert_eq!(
            ssh("git@github.com: Permission denied (publickey)."),
            GitFailure::KeyRefused
        );
        assert_eq!(
            ssh("Host key verification failed."),
            GitFailure::HostUnknown
        );
        assert_eq!(
            ssh("ERROR: Permission to flux/aurora.git denied to somebody."),
            GitFailure::Forbidden
        );
        assert_eq!(
            ssh("ERROR: Repository not found."),
            GitFailure::NoRepository
        );
        assert_eq!(
            ssh("fatal: '/tmp/none.git' does not appear to be a git repository"),
            GitFailure::NoRepository
        );
        // The tail alone says nothing.
        assert_eq!(failure(SSH_TAIL), GitFailure::Other);
    }

    #[test]
    fn https_failures_are_told_apart() {
        assert_eq!(
            failure(
                "fatal: unable to access 'https://127.0.0.1:1/x.git/': Failed to connect to 127.0.0.1 port 1 after 0 ms: Couldn't connect to server"
            ),
            GitFailure::NoConnection
        );
        assert_eq!(
            failure(
                "fatal: unable to access 'https://nohost.invalid/x.git/': Could not resolve host: nohost.invalid"
            ),
            GitFailure::NoConnection
        );
        assert_eq!(
            failure(
                "remote: Invalid username or token.\nfatal: Authentication failed for 'https://github.com/x/y.git/'"
            ),
            GitFailure::LoginRefused
        );
        assert_eq!(
            failure(
                "fatal: could not read Username for 'https://github.com': terminal prompts disabled"
            ),
            GitFailure::LoginRefused
        );
        assert_eq!(
            failure(
                "remote: Permission to x/y.git denied to z.\nfatal: unable to access 'https://github.com/x/y.git/': The requested URL returned error: 403"
            ),
            GitFailure::Forbidden
        );
        assert_eq!(
            failure(
                "remote: Repository not found.\nfatal: repository 'https://github.com/x/none.git/' not found"
            ),
            GitFailure::NoRepository
        );
    }

    #[test]
    fn a_branch_with_its_own_commits_is_not_the_servers_fault() {
        let diverged = failure("fatal: Not possible to fast-forward, aborting.");
        assert_eq!(diverged, GitFailure::Diverged);
        assert_eq!(diverged.title(Some("origin"), "Pull failed"), "Pull failed");
    }

    #[test]
    fn other_failures_keep_the_title_of_the_operation() {
        let hook = failure("! main → origin/main [remote rejected] (pre-receive hook declined)");
        assert_eq!(hook, GitFailure::Other);
        assert_eq!(hook.title(Some("origin"), "Push failed"), "Push failed");
        assert_eq!(GitFailure::of(&GitError::Canceled), GitFailure::Other);
        assert_eq!(
            GitFailure::KeyRefused.title(Some("origin"), "Push failed"),
            "No access to origin"
        );
        assert_eq!(
            GitFailure::NoConnection.title(None, "Fetch failed"),
            "No connection to the server"
        );
    }
}
