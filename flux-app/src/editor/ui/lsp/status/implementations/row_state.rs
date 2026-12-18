use flux_lsp::Health;

use crate::editor::ui::lsp::status::{RowState, Tone, plain_message};
use crate::i18n::{tr, trf, trn};

impl RowState {
    /// The state's line and its tone.
    pub(in crate::editor::ui::lsp::status) fn describe(&self, documents: usize) -> (String, Tone) {
        match self {
            RowState::Starting => (tr("Starting…").to_string(), Tone::Busy),
            RowState::Installing(Some(fraction)) => (
                format!(
                    "{} {}%",
                    tr("Installing…"),
                    (fraction.clamp(0., 1.) * 100.).round() as u32
                ),
                Tone::Busy,
            ),
            RowState::Installing(None) => (tr("Installing…").to_string(), Tone::Busy),
            RowState::Running if documents == 0 => (tr("Running").to_string(), Tone::Good),
            RowState::Running => (
                format!(
                    "{} · {}",
                    tr("Running"),
                    trn(documents, "{n} file", "{n} files")
                ),
                Tone::Good,
            ),
            RowState::Busy {
                title,
                message,
                percentage,
            } => {
                let detail = match (percentage, message) {
                    (Some(percentage), _) => format!("{percentage}%"),
                    (None, Some(message)) => message.clone(),
                    (None, None) => String::new(),
                };
                let text = [title.as_deref().unwrap_or_default(), &detail]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                let text = if text.is_empty() {
                    tr("Working…").to_string()
                } else {
                    text
                };
                (text, Tone::Busy)
            }
            RowState::Problem(status) => {
                let message = plain_message(status.message.as_deref().unwrap_or(""));
                let headline = message
                    .lines()
                    .next()
                    .map(str::to_string)
                    .unwrap_or_else(|| tr("The project isn't loaded").to_string());
                let tone = if status.health == Health::Error {
                    Tone::Error
                } else {
                    Tone::Warning
                };
                (headline, tone)
            }
            RowState::Stopped => (tr("Stopped").to_string(), Tone::Quiet),
            RowState::Failed(reason) => (trf("Stopped: {0}", &[reason]), Tone::Error),
            RowState::NotInstalled => (tr("Not installed").to_string(), Tone::Quiet),
            RowState::CannotInstall(reason) => (reason.clone(), Tone::Quiet),
            RowState::InstallFailed(reason) => {
                (trf("Couldn't install: {0}", &[reason]), Tone::Error)
            }
        }
    }

    /// The process is there to stop.
    pub(in crate::editor::ui::lsp::status) fn stoppable(&self) -> bool {
        matches!(
            self,
            RowState::Starting
                | RowState::Running
                | RowState::Busy { .. }
                | RowState::Problem(_)
                | RowState::Installing(_)
        )
    }

    /// Restart starts it again; for a stopped or failed one it is "Start".
    pub(in crate::editor::ui::lsp::status) fn startable(&self) -> bool {
        !matches!(self, RowState::NotInstalled | RowState::CannotInstall(_))
    }

    pub(in crate::editor::ui::lsp::status) fn running(&self) -> bool {
        matches!(
            self,
            RowState::Running | RowState::Busy { .. } | RowState::Problem(_)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_lsp::ServerStatus;

    #[test]
    fn states_read_short_and_say_what_can_be_done() {
        let (text, tone) = RowState::Running.describe(3);
        assert_eq!((text.as_str(), tone), ("Running · 3 files", Tone::Good));
        let (text, _) = RowState::Busy {
            title: Some("Indexing".into()),
            message: Some("12/40".into()),
            percentage: Some(30),
        }
        .describe(1);
        assert_eq!(text, "Indexing 30%");
        let problem = RowState::Problem(ServerStatus {
            health: Health::Warning,
            quiescent: true,
            message: Some("Failed to discover workspace.\nMore.".into()),
        });
        assert_eq!(
            problem.describe(0),
            ("Failed to discover workspace.".to_string(), Tone::Warning)
        );
        assert!(problem.stoppable() && problem.startable() && problem.running());
        assert!(!RowState::Stopped.stoppable() && RowState::Stopped.startable());
        assert!(!RowState::NotInstalled.startable());
        assert!(RowState::Failed("exit 1".into()).startable());
    }
}
