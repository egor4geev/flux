//! The notification of a server's problem.

use flux_lsp::{Health, ServerStatus};
use gpui::Action;

use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::editor::actions::{RestartServer, ShowServerLog};
use crate::editor::lsp::ServerKey;
use crate::editor::lsp::settings::ConfigureServer;
use crate::i18n::tr;

// --- The notification ---

/// A server's message as plain text: Markdown links become their text, code marks go; blank
/// lines between paragraphs too.
pub(crate) fn plain_message(message: &str) -> String {
    let mut text = String::with_capacity(message.len());
    let mut rest = message;
    // `[label](url)` → `label`.
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let link = after.find("](").and_then(|close| {
            let url = &after[close + 2..];
            url.find(')').map(|end| (close, close + 2 + end + 1))
        });
        match link {
            Some((label_end, link_end)) => {
                text.push_str(&rest[..open]);
                text.push_str(&after[..label_end]);
                rest = &after[link_end..];
            }
            None => {
                text.push_str(&rest[..=open]);
                rest = after;
            }
        }
    }
    text.push_str(rest);
    text.replace('`', "")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The notification about a project the server couldn't load: the server's first line in the
/// title, the rest and the last error it printed (cargo's "unclosed table…") in the body.
pub(crate) fn problem_notification(
    key: &ServerKey,
    status: &ServerStatus,
    last_error: Option<String>,
) -> Notification {
    let message = plain_message(status.message.as_deref().unwrap_or(""));
    let mut lines = message.lines();
    let headline = lines
        .next()
        .map(str::to_string)
        .unwrap_or_else(|| tr("The project isn't loaded").to_string());
    let mut body: Vec<String> = lines.map(str::to_string).collect();
    body.extend(last_error);
    let notification = match status.health {
        Health::Error => Notification::error(format!("{}: {headline}", key.name)),
        _ => Notification::warning(format!("{}: {headline}", key.name)),
    };
    let notification = if body.is_empty() {
        notification
    } else {
        notification.body(body.join("\n"))
    };
    notification
        .action(tr("Restart"), RestartServer(key.clone()))
        .action(
            tr("Configure…"),
            ConfigureServer {
                name: key.name.clone(),
            },
        )
        .action(tr("Show Log"), ShowServerLog(key.clone()))
        .group(NotificationGroup::LanguageServers)
}

/// Whether `card` is the project problem notification of the server named `server`.
pub(crate) fn is_problem_of(card: &Notification, server: &str) -> bool {
    card.group == NotificationGroup::LanguageServers
        && card.offers(&[ShowServerLog::name_for_type()])
        && card
            .title
            .strip_prefix(server)
            .is_some_and(|rest| rest.starts_with(": "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::notifications;
    use crate::editor::ui::lsp::status::log_path;
    use std::path::{Path, PathBuf};

    fn key(name: &str, root: &str) -> ServerKey {
        ServerKey {
            name: name.into(),
            root: PathBuf::from(root),
        }
    }

    #[test]
    fn markdown_of_a_message_becomes_plain_text() {
        let message = "Failed to discover workspace.\nConsider adding the `Cargo.toml` of the \
                       workspace to the [`linkedProjects`](https://rust-analyzer.github.io/book/\
                       configuration.html#linkedProjects) setting.\n\nFailed to load workspaces.";
        assert_eq!(
            plain_message(message),
            "Failed to discover workspace.\nConsider adding the Cargo.toml of the workspace to \
             the linkedProjects setting.\nFailed to load workspaces."
        );
        assert_eq!(plain_message("a [b] c [d](e"), "a [b] c [d](e");
        assert_eq!(plain_message(""), "");
    }

    #[test]
    fn the_problem_notification_and_its_expiry() {
        let status = ServerStatus {
            health: Health::Error,
            quiescent: true,
            message: Some("Failed to load workspaces.".into()),
        };
        let server = key("rust-analyzer", "/work/proj");
        let card = problem_notification(
            &server,
            &status,
            Some("unclosed table, expected `]` (Cargo.toml:5:14)".into()),
        );
        assert_eq!(
            card.title.as_ref(),
            "rust-analyzer: Failed to load workspaces."
        );
        assert_eq!(
            card.body.as_ref().map(|body| body.as_ref()),
            Some("unclosed table, expected `]` (Cargo.toml:5:14)")
        );
        assert_eq!(card.kind, notifications::NotificationKind::Error);
        assert!(card.offers(&["language_server::RestartServer"]));
        assert!(card.offers(&["language_server::ConfigureServer"]));
        assert!(is_problem_of(&card, "rust-analyzer"));
        assert!(!is_problem_of(&card, "rust"));
        // A server's own message (window/showMessage) is not it.
        let message = Notification::error("rust-analyzer")
            .body("boom")
            .group(NotificationGroup::LanguageServers);
        assert!(!is_problem_of(&message, "rust-analyzer"));

        let warning = ServerStatus {
            health: Health::Warning,
            quiescent: true,
            message: Some("Failed to discover workspace.\nConsider it.".into()),
        };
        let card = problem_notification(&server, &warning, None);
        assert_eq!(card.kind, notifications::NotificationKind::Warning);
        assert_eq!(
            card.body.as_ref().map(|body| body.as_ref()),
            Some("Consider it.")
        );
    }

    #[test]
    fn the_log_file_is_named_after_the_server_and_the_project() {
        let temp = Path::new("/tmp/x");
        assert_eq!(
            log_path(temp, &key("rust-analyzer", "/work/flux")),
            PathBuf::from("/tmp/x/flux-lsp-logs/rust-analyzer (flux).log")
        );
        assert_eq!(
            log_path(temp, &key("a/b", "/")),
            PathBuf::from("/tmp/x/flux-lsp-logs/a-b.log")
        );
    }
}
