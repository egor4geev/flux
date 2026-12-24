//! What the panel says of the language servers that don't check the code.

use flux_lsp::Health;

use crate::lsp::status::{RowState, ServerRow, plain_message};
use crate::ui::problems::ServerCard;
use flux_base::components::NoticeKind;
use flux_base::i18n::{tr, trf};

/// The cards over the list: a server that stopped, couldn't be installed, or couldn't load the
/// project. One that isn't installed only counts when no other server works.
pub(in crate::ui::problems) fn server_cards(servers: &[ServerRow]) -> Vec<ServerCard> {
    let none_works = !servers.iter().any(|server| works(&server.state));
    servers
        .iter()
        .filter_map(|server| card(server, none_works))
        .collect()
}

fn works(state: &RowState) -> bool {
    !matches!(
        state,
        RowState::Stopped
            | RowState::Failed(_)
            | RowState::NotInstalled
            | RowState::CannotInstall(_)
            | RowState::InstallFailed(_)
    )
}

fn card(server: &ServerRow, none_works: bool) -> Option<ServerCard> {
    let name = server.key.name();
    let restart = tr("Restart");
    let (kind, title, detail, start) = match &server.state {
        RowState::Failed(_) => (
            NoticeKind::Error,
            trf("{0} has stopped", &[&name]),
            tr("The list of problems will be back after a restart.").to_string(),
            restart,
        ),
        RowState::InstallFailed(reason) => (
            NoticeKind::Error,
            trf("{0} isn’t installed", &[&name]),
            reason.clone(),
            tr("Try Again"),
        ),
        RowState::Problem(status) => (
            match status.health {
                Health::Error => NoticeKind::Error,
                _ => NoticeKind::Warning,
            },
            trf("{0} couldn’t load the project", &[&name]),
            status
                .message
                .as_deref()
                .map(plain_message)
                .and_then(|message| message.lines().next().map(str::to_string))
                .unwrap_or_default(),
            restart,
        ),
        RowState::Stopped => (
            NoticeKind::Info,
            trf("{0} is turned off", &[&name]),
            tr("The list of problems will be back once it starts.").to_string(),
            tr("Turn On"),
        ),
        RowState::NotInstalled if none_works => (
            NoticeKind::Info,
            trf("{0} isn’t installed", &[&name]),
            tr("Without it, the code of its files isn’t checked.").to_string(),
            tr("Try Again"),
        ),
        RowState::CannotInstall(reason) if none_works => (
            NoticeKind::Info,
            trf("{0} isn’t installed", &[&name]),
            reason.clone(),
            tr("Try Again"),
        ),
        _ => return None,
    };
    Some(ServerCard {
        key: server.key.clone(),
        kind,
        title,
        detail,
        start,
        has_log: server.has_log,
    })
}

/// A server is on its way: what to say while the list is empty.
pub(in crate::ui::problems) fn starting_server(servers: &[ServerRow]) -> Option<String> {
    servers.iter().find_map(|server| match server.state {
        RowState::Starting => Some(tr("The language server is starting…").to_string()),
        RowState::Installing(Some(fraction)) => Some(trf(
            "Installing {0}… {1}%",
            &[
                &server.key.name(),
                &((fraction.clamp(0., 1.) * 100.).round() as u32),
            ],
        )),
        RowState::Installing(None) => Some(trf("Installing {0}…", &[&server.key.name()])),
        _ => None,
    })
}

/// The server that is still at work: an empty list isn't its last word.
pub(in crate::ui::problems) fn busy_server(servers: &[ServerRow]) -> Option<&str> {
    servers
        .iter()
        .find(|server| matches!(server.state, RowState::Busy { .. }))
        .map(|server| server.key.name())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lsp::ServerKey;
    use flux_lsp::ServerStatus;

    fn server(name: &str, state: RowState) -> ServerRow {
        ServerRow {
            key: ServerKey {
                name: name.into(),
                root: "/p".into(),
            },
            extension: None,
            documents: 1,
            state,
            last_error: None,
            has_log: true,
        }
    }

    fn titles(servers: &[ServerRow]) -> Vec<String> {
        server_cards(servers)
            .into_iter()
            .map(|card| card.title)
            .collect()
    }

    #[test]
    fn a_stopped_server_says_so_beside_one_that_works() {
        let servers = [
            server("rust-analyzer", RowState::Failed("exit 101".into())),
            server("taplo", RowState::Running),
        ];
        assert_eq!(titles(&servers), ["rust-analyzer has stopped"]);
        assert!(titles(&[server("taplo", RowState::Running)]).is_empty());
    }

    #[test]
    fn a_server_that_isnt_installed_counts_only_alone() {
        let missing = || server("taplo", RowState::NotInstalled);
        let working = server("rust-analyzer", RowState::Starting);
        assert!(titles(&[working, missing()]).is_empty());
        assert_eq!(titles(&[missing()]), ["taplo isn’t installed"]);
    }

    #[test]
    fn a_project_that_isnt_loaded_is_told_in_one_line() {
        let status = ServerStatus {
            health: Health::Warning,
            quiescent: true,
            message: Some("Failed to load `flux`.\nMore.".into()),
        };
        let cards = server_cards(&[server("rust-analyzer", RowState::Problem(status))]);
        assert_eq!(cards[0].title, "rust-analyzer couldn’t load the project");
        assert_eq!(cards[0].detail, "Failed to load flux.");
    }

    #[test]
    fn a_server_on_its_way_and_one_at_work() {
        let servers = [
            server("taplo", RowState::Running),
            server("rust-analyzer", RowState::Installing(Some(0.424))),
        ];
        assert_eq!(
            starting_server(&servers).as_deref(),
            Some("Installing rust-analyzer… 42%")
        );
        assert_eq!(busy_server(&servers), None);
        let busy = RowState::Busy {
            title: Some("Indexing".into()),
            message: None,
            percentage: None,
        };
        let servers = [server("rust-analyzer", busy)];
        assert_eq!(busy_server(&servers), Some("rust-analyzer"));
        assert_eq!(starting_server(&servers), None);
    }
}
