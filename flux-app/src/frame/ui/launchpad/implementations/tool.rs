use gpui::Action;

use crate::base::icons::IconName;
use crate::flows::view;
use crate::frame::notifications_panel;
use crate::frame::ui::launchpad::{ToggleClaude, ToggleCommit, ToggleTerminal, Tool};
use crate::git;
use crate::i18n::tr;
use crate::project::file_tree;
use crate::search::project_search;
use crate::terminal::actions::TogglePanel;

impl Tool {
    /// The tools at the bottom of the strip, above Settings: the windows of the right island.
    pub const BOTTOM: [Tool; 1] = [Tool::Notifications];

    /// Order in the strip, top to bottom.
    pub const ALL: [Tool; 7] = [
        Tool::Project,
        Tool::Commit,
        Tool::Claude,
        Tool::Flows,
        Tool::FindInFiles,
        Tool::Terminal,
        Tool::Git,
    ];

    pub(in crate::frame::ui::launchpad) fn icon(self) -> IconName {
        match self {
            Tool::Project => IconName::Project,
            Tool::Commit => IconName::Commit,
            Tool::FindInFiles => IconName::FindInFiles,
            Tool::Terminal => IconName::Terminal,
            Tool::Git => IconName::GitLog,
            Tool::Claude => IconName::Agents,
            Tool::Flows => IconName::Flows,
            Tool::Notifications => IconName::Bell,
        }
    }

    pub(in crate::frame::ui::launchpad) fn label(self) -> &'static str {
        match self {
            Tool::Project => tr("Project"),
            Tool::Commit => tr("Commit"),
            Tool::FindInFiles => tr("Find in Files"),
            Tool::Terminal => tr("Terminal"),
            Tool::Git => tr("Git"),
            Tool::Claude => tr("Agents"),
            Tool::Flows => tr("Automations"),
            Tool::Notifications => tr("Notifications"),
        }
    }

    /// The action that opens and closes the tool's window.
    pub(in crate::frame::ui::launchpad) fn action(self) -> Box<dyn Action> {
        match self {
            Tool::Project => Box::new(file_tree::ToggleOpen),
            Tool::Commit => Box::new(ToggleCommit),
            Tool::FindInFiles => Box::new(project_search::Toggle),
            Tool::Terminal => Box::new(ToggleTerminal),
            Tool::Git => Box::new(git::ToggleGitWindow),
            Tool::Claude => Box::new(ToggleClaude),
            Tool::Flows => Box::new(view::Toggle),
            Tool::Notifications => Box::new(notifications_panel::Toggle),
        }
    }

    /// The tooltip shows the keyboard action where the icon has its own action.
    pub(in crate::frame::ui::launchpad) fn keys_action(self) -> Box<dyn Action> {
        match self {
            Tool::Commit => Box::new(git::ToggleCommitWindow),
            Tool::Terminal => Box::new(TogglePanel),
            Tool::Claude => Box::new(crate::agents::ToggleClaude),
            tool => tool.action(),
        }
    }
}
