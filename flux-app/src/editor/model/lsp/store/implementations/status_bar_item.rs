//! The servers' state in the status bar: the most important one, shortened.

use flux_lsp::lsp_types::MessageType;
use flux_lsp::{Health, install};
use gpui::{
    Div, EntityId, InteractiveElement, IntoElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::UiColors;
use crate::editor::lsp::status;
use crate::editor::model::lsp::store::{LspStore, ServerSummary, Status, StatusLine, Tone};
use crate::i18n::{tr, trf};

/// Longer status texts are shortened with "…": the status bar shares its width with the position,
/// language, and line endings.
const STATUS_MAX_CHARS: usize = 48;

/// The most important state among the servers: a stopped server, then a project a server couldn't
/// load, then a message from a server, then work in progress, then starting; otherwise the names
/// of the running servers. A click on any of it opens the servers' popup.
pub(crate) fn status_line(servers: &[ServerSummary]) -> Option<StatusLine> {
    if let Some((server, reason)) = servers.iter().find_map(|server| match server.status {
        Status::Failed(reason) => Some((server, reason)),
        _ => None,
    }) {
        return Some(StatusLine {
            text: trf("{0} stopped", &[&server.name]),
            tooltip: Some(reason.clone()),
            tone: Tone::Error,
        });
    }
    if let Some((server, reason)) = servers.iter().find_map(|server| match server.status {
        Status::InstallFailed(reason) => Some((server, reason)),
        _ => None,
    }) {
        return Some(StatusLine {
            text: trf("Couldn't install {0}", &[&server.name]),
            tooltip: Some(install_reason(reason)),
            tone: Tone::Error,
        });
    }
    if let Some((server, status)) = servers
        .iter()
        .find_map(|server| server.health.map(|status| (server, status)))
    {
        let message = status::plain_message(status.message.as_deref().unwrap_or(""));
        let headline = message
            .lines()
            .next()
            .map(str::to_string)
            .unwrap_or_else(|| tr("The project isn't loaded").to_string());
        return Some(StatusLine {
            text: format!("{}: {headline}", server.name),
            tooltip: (!message.is_empty()).then_some(message),
            tone: if status.health == Health::Error {
                Tone::Error
            } else {
                Tone::Warning
            },
        });
    }
    if let Some((server, (kind, text))) = servers
        .iter()
        .find_map(|server| server.message.map(|message| (server, message)))
    {
        let first_line = text.lines().next().unwrap_or_default();
        return Some(StatusLine {
            text: format!("{}: {first_line}", server.name),
            tooltip: Some(text.clone()),
            tone: if *kind == MessageType::ERROR {
                Tone::Error
            } else {
                Tone::Warning
            },
        });
    }
    if let Some((server, progress)) = servers.iter().find_map(|server| match server.status {
        Status::Installing(progress) => Some((server, progress)),
        _ => None,
    }) {
        let mut text = trf("Installing {0}…", &[&server.name]);
        if let Some(fraction) = progress.as_ref().and_then(|progress| progress.fraction) {
            text = format!("{text} {}%", (fraction.clamp(0., 1.) * 100.).round() as u32);
        }
        return Some(StatusLine {
            text,
            // What is going on right now ("Downloading Node.js"), from the installer.
            tooltip: progress.as_ref().map(|progress| progress.text.clone()),
            tone: Tone::Quiet,
        });
    }
    if let Some((server, progress)) = servers
        .iter()
        .find_map(|server| server.progress.map(|progress| (server, progress)))
    {
        let detail = match (progress.percentage, &progress.message) {
            (Some(percentage), _) => format!("{percentage}%"),
            (None, Some(message)) => message.clone(),
            (None, None) => String::new(),
        };
        let what = [progress.title.as_deref().unwrap_or_default(), &detail]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        return Some(StatusLine {
            text: if what.is_empty() {
                server.name.to_string()
            } else {
                format!("{} · {what}", server.name)
            },
            tooltip: None,
            tone: Tone::Quiet,
        });
    }
    if let Some(server) = servers
        .iter()
        .find(|server| *server.status == Status::Starting)
    {
        return Some(StatusLine {
            text: format!("{} · {}", server.name, tr("Starting…")),
            tooltip: None,
            tone: Tone::Quiet,
        });
    }
    if let Some((server, reason)) = servers.iter().find_map(|server| match server.status {
        Status::CannotInstall(reason) => Some((server, reason)),
        _ => None,
    }) {
        return Some(StatusLine {
            text: format!("{}: {}", server.name, install_reason(reason)),
            tooltip: None,
            tone: Tone::Quiet,
        });
    }
    if let Some(server) = servers
        .iter()
        .find(|server| *server.status == Status::NotInstalled)
    {
        return Some(StatusLine {
            text: trf("{0} is not installed", &[&server.name]),
            tooltip: Some(tr("Automatic installation is off: install it in Settings").to_string()),
            tone: Tone::Quiet,
        });
    }
    if let Some(server) = servers
        .iter()
        .find(|server| *server.status == Status::Stopped)
    {
        return Some(StatusLine {
            text: format!("{} · {}", server.name, tr("Stopped")),
            tooltip: None,
            tone: Tone::Quiet,
        });
    }
    let mut names: Vec<&str> = servers
        .iter()
        .filter(|server| *server.status == Status::Running)
        .map(|server| server.name)
        .collect();
    names.sort_unstable();
    names.dedup();
    (!names.is_empty()).then(|| StatusLine {
        text: names.join(" · "),
        tooltip: None,
        tone: Tone::Quiet,
    })
}

/// The installer's reasons (its constants), in the UI language; others — as they are.
pub(crate) fn install_reason(reason: &str) -> String {
    match reason {
        install::NEEDS_GO => tr("Needs Go").into(),
        install::UNSUPPORTED => tr("Can't be installed on this system").into(),
        install::NO_INSTALLER => tr("Flux can't install it").into(),
        install::CANCELED => tr("Installation canceled").into(),
        other => other.to_string(),
    }
}

/// Status of the active document's servers (`editor`; all servers without one) for the window
/// status bar ("rust-analyzer · Indexing 40%", "Installing pyright… 40%"), if any; a click opens
/// the window's servers ([`crate::editor::lsp::status`]).
pub fn status_item(
    store: &LspStore,
    editor: Option<EntityId>,
    ui: UiColors,
) -> Option<impl IntoElement + use<>> {
    let status = store.status(editor)?;
    let (color, icon_name) = match status.tone {
        Tone::Quiet => (ui.dim, None),
        Tone::Warning => (ui.warning, Some(IconName::Warning)),
        Tone::Error => (ui.error, Some(IconName::Error)),
    };
    let item: Stateful<Div> = div()
        .id("lsp-status")
        .flex_none()
        .flex()
        .items_center()
        .gap_1p5()
        .whitespace_nowrap()
        .text_color(color)
        .children(icon_name.map(|name| icon(name, color).size(px(13.))))
        .child(shorten(&status.text, STATUS_MAX_CHARS));
    let item = match status.tooltip {
        Some(tooltip) => item.tooltip(ui::tooltip(tooltip, None)),
        None => item.tooltip(ui::tooltip(tr("Language Servers"), None)),
    };
    // It fades in as it comes (`crate::base::motion`).
    Some(
        crate::base::motion::Appear::fade().apply(
            "lsp-status-appear",
            div()
                .flex_none()
                .child(status::clickable_status(item, &store.status_ui, ui)),
        ),
    )
}

/// `text` cut to `max` characters with "…".
fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut short: String = text.chars().take(max.saturating_sub(1)).collect();
    short.push('…');
    short
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::model::lsp::store::Progress;
    use flux_lsp::ServerStatus;

    fn summary<'a>(name: &'a str, status: &'a Status) -> ServerSummary<'a> {
        ServerSummary {
            name,
            status,
            progress: None,
            message: None,
            health: None,
        }
    }

    #[test]
    fn status_shows_the_most_important_state() {
        let running = Status::Running;
        let starting = Status::Starting;
        let failed = Status::Failed("exit status: 1".into());
        assert_eq!(status_line(&[]), None);

        let line = status_line(&[summary("rust-analyzer", &running)]).unwrap();
        assert_eq!(
            (line.text.as_str(), line.tone),
            ("rust-analyzer", Tone::Quiet)
        );
        let line = status_line(&[
            summary("gopls", &running),
            summary("rust-analyzer", &running),
        ]);
        assert_eq!(line.unwrap().text, "gopls · rust-analyzer");

        let line = status_line(&[summary("gopls", &starting)]).unwrap();
        assert_eq!(line.text, "gopls · Starting…");

        // A stopped server wins over everything; the reason is in the tooltip.
        let line = status_line(&[
            summary("gopls", &running),
            summary("rust-analyzer", &failed),
        ])
        .unwrap();
        assert_eq!(line.text, "rust-analyzer stopped");
        assert_eq!(line.tone, Tone::Error);
        assert!(line.tooltip.unwrap().starts_with("exit status: 1"));

        // Stopped in the popup: quiet.
        let stopped = Status::Stopped;
        let line = status_line(&[summary("gopls", &stopped)]).unwrap();
        assert_eq!(
            (line.text.as_str(), line.tone),
            ("gopls · Stopped", Tone::Quiet)
        );
    }

    #[test]
    fn a_project_the_server_couldnt_load_is_shown_over_its_work() {
        let running = Status::Running;
        let indexing = Progress {
            token: "t".into(),
            title: Some("Fetching".into()),
            message: None,
            percentage: None,
        };
        let warning = ServerStatus {
            health: Health::Warning,
            quiescent: true,
            message: Some(
                "Failed to discover workspace.\nConsider adding the `Cargo.toml` of the workspace \
                 to the [`linkedProjects`](https://rust-analyzer.github.io/book) setting."
                    .into(),
            ),
        };
        let line = status_line(&[ServerSummary {
            progress: Some(&indexing),
            health: Some(&warning),
            ..summary("rust-analyzer", &running)
        }])
        .unwrap();
        assert_eq!(line.text, "rust-analyzer: Failed to discover workspace.");
        assert_eq!(line.tone, Tone::Warning);
        assert_eq!(
            line.tooltip.as_deref(),
            Some(
                "Failed to discover workspace.\nConsider adding the Cargo.toml of the workspace \
                 to the linkedProjects setting."
            )
        );
        let error = ServerStatus {
            health: Health::Error,
            quiescent: true,
            message: Some("Failed to load workspaces.".into()),
        };
        let line = status_line(&[ServerSummary {
            health: Some(&error),
            ..summary("rust-analyzer", &running)
        }])
        .unwrap();
        assert_eq!(
            (line.text.as_str(), line.tone),
            ("rust-analyzer: Failed to load workspaces.", Tone::Error)
        );
        // A stopped server still comes first.
        let failed = Status::Failed("exit".into());
        let line = status_line(&[
            ServerSummary {
                health: Some(&error),
                ..summary("rust-analyzer", &running)
            },
            summary("gopls", &failed),
        ])
        .unwrap();
        assert_eq!(line.text, "gopls stopped");
    }

    #[test]
    fn status_shows_progress_and_messages() {
        let running = Status::Running;
        let indexing = Progress {
            token: "t".into(),
            title: Some("Indexing".into()),
            message: Some("3/40 (serde)".into()),
            percentage: Some(40),
        };
        let fetching = Progress {
            percentage: None,
            title: Some("Fetching".into()),
            message: Some("cargo metadata".into()),
            ..indexing.clone()
        };
        let busy = |progress| ServerSummary {
            progress: Some(progress),
            ..summary("rust-analyzer", &running)
        };
        assert_eq!(
            status_line(&[busy(&indexing)]).unwrap().text,
            "rust-analyzer · Indexing 40%"
        );
        assert_eq!(
            status_line(&[busy(&fetching)]).unwrap().text,
            "rust-analyzer · Fetching cargo metadata"
        );

        let message = (MessageType::WARNING, "Failed to load\ndetails".to_string());
        let line = status_line(&[ServerSummary {
            message: Some(&message),
            ..busy(&indexing)
        }])
        .unwrap();
        assert_eq!(line.text, "rust-analyzer: Failed to load");
        assert_eq!(line.tone, Tone::Warning);
        assert_eq!(line.tooltip.as_deref(), Some("Failed to load\ndetails"));
    }

    #[test]
    fn status_shows_installs() {
        let installing = Status::Installing(Some(install::Progress {
            text: "Downloading Node.js".into(),
            fraction: Some(0.4),
        }));
        let line = status_line(&[summary("pyright", &installing)]).unwrap();
        assert_eq!(line.text, "Installing pyright… 40%");
        assert_eq!(line.tooltip.as_deref(), Some("Downloading Node.js"));
        assert_eq!(line.tone, Tone::Quiet);

        let just_started = Status::Installing(None);
        let line = status_line(&[summary("pyright", &just_started)]).unwrap();
        assert_eq!(line.text, "Installing pyright…");

        // Can't be installed here: quiet, with the reason.
        let no_go = Status::CannotInstall(install::NEEDS_GO.into());
        let line = status_line(&[summary("gopls", &no_go)]).unwrap();
        assert_eq!(
            (line.text.as_str(), line.tone),
            ("gopls: Needs Go", Tone::Quiet)
        );

        // A failed install is an error; it wins over an install elsewhere.
        let offline = Status::InstallFailed("no network".into());
        let line =
            status_line(&[summary("ruff", &installing), summary("pyright", &offline)]).unwrap();
        assert_eq!(line.text, "Couldn't install pyright");
        assert_eq!(line.tone, Tone::Error);
        assert!(line.tooltip.unwrap().starts_with("no network"));
    }

    #[test]
    fn long_status_is_shortened() {
        assert_eq!(shorten("rust-analyzer", 20), "rust-analyzer");
        assert_eq!(shorten("abcdef", 4), "abc…");
    }
}
