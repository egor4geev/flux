//! The error cards of git's operations, and what Flux says when git is missing.

use flux_git::GitError;

use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::git::actions::ShowGitOutput;
use crate::i18n::tr;

/// An error card: `title` ("Checkout failed"), a line under it, and git's whole output behind
/// "Details" when there is more to it than one line.
pub(crate) fn error_notification(title: &str, body: &str, details: Option<&str>) -> Notification {
    let mut notification = Notification::error(title.to_string()).group(NotificationGroup::Git);
    if !body.is_empty() {
        notification = notification.body(body.to_string());
    }
    if let Some(details) = details
        && details
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count()
            > 1
    {
        notification = notification.action(
            tr("Details"),
            ShowGitOutput {
                title: title.to_string(),
                output: details.to_string(),
            },
        );
    }
    notification
}

/// What Flux says when git isn't installed: on Windows where to get it (Git for Windows has no
/// stand-in on the system); on macOS as it always did.
pub(in crate::git::model::store) fn git_missing(windows: bool) -> String {
    match windows {
        true => {
            tr("Git isn't installed. Install Git for Windows from git-scm.com, then restart Flux.")
                .to_string()
        }
        false => GitError::NotInstalled.to_string(),
    }
}
