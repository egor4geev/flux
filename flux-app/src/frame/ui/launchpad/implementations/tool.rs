use gpui::Action;

use crate::base::icons::IconName;
use crate::debug;
use crate::editor::diagnostics;
use crate::flows::view;
use crate::frame::ui::launchpad::{
    ToggleBoards, ToggleClaude, ToggleCommit, ToggleProblems, ToggleTerminal, Tool,
};
use crate::frame::{notifications_panel, settings_view};
use crate::git;
use crate::i18n::tr;
use crate::project::file_tree;
use crate::run;
use crate::search::project_search;
use crate::terminal::actions::TogglePanel;

impl Tool {
    /// The tool of a stable id ([`TOOLS`](crate::base::settings::TOOLS)).
    pub(in crate::frame::ui::launchpad) fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "agents" => Tool::Agents,
            "project" => Tool::Project,
            "search" => Tool::FindInFiles,
            "commit" => Tool::Commit,
            "boards" => Tool::Boards,
            "flows" => Tool::Flows,
            "terminal" => Tool::Terminal,
            "git" => Tool::Git,
            "problems" => Tool::Problems,
            "run" => Tool::Run,
            "debug" => Tool::Debug,
            "notifications" => Tool::Notifications,
            "settings" => Tool::Settings,
            _ => return None,
        })
    }

    pub(in crate::frame::ui::launchpad) fn icon(self) -> IconName {
        match self {
            Tool::Project => IconName::Project,
            Tool::Commit => IconName::Commit,
            Tool::FindInFiles => IconName::FindInFiles,
            Tool::Terminal => IconName::Terminal,
            Tool::Git => IconName::GitLog,
            Tool::Problems => IconName::Warning,
            Tool::Run => IconName::Flask,
            Tool::Debug => IconName::Bug,
            Tool::Agents => IconName::Agents,
            Tool::Boards => IconName::Gallery,
            Tool::Flows => IconName::Flows,
            Tool::Notifications => IconName::Bell,
            Tool::Settings => IconName::Settings,
        }
    }

    pub(in crate::frame::ui::launchpad) fn label(self) -> &'static str {
        match self {
            Tool::Project => tr("Project"),
            Tool::Commit => tr("Commit"),
            Tool::FindInFiles => tr("Find in Files"),
            Tool::Terminal => tr("Terminal"),
            Tool::Git => tr("Git"),
            Tool::Problems => tr("Problems"),
            Tool::Run => tr("Run & Tests"),
            Tool::Debug => tr("Debug"),
            Tool::Agents => tr("Agents"),
            Tool::Boards => tr("Boards"),
            Tool::Flows => tr("Automations"),
            Tool::Notifications => tr("Notifications"),
            Tool::Settings => tr("Settings"),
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
            Tool::Problems => Box::new(ToggleProblems),
            Tool::Run => Box::new(run::actions::SwitchPanel),
            Tool::Debug => Box::new(debug::actions::SwitchPanel),
            Tool::Agents => Box::new(ToggleClaude),
            Tool::Boards => Box::new(ToggleBoards),
            Tool::Flows => Box::new(view::Toggle),
            Tool::Notifications => Box::new(notifications_panel::Toggle),
            Tool::Settings => Box::new(settings_view::Toggle),
        }
    }

    /// The tooltip shows the keyboard action where the icon has its own action.
    pub(in crate::frame::ui::launchpad) fn keys_action(self) -> Box<dyn Action> {
        match self {
            Tool::Commit => Box::new(git::ToggleCommitWindow),
            Tool::Terminal => Box::new(TogglePanel),
            Tool::Problems => Box::new(diagnostics::ToggleProblems),
            Tool::Run => Box::new(run::actions::TogglePanel),
            Tool::Debug => Box::new(debug::actions::TogglePanel),
            Tool::Agents => Box::new(crate::agents::ToggleClaude),
            tool => tool.action(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::settings::TOOLS;

    #[test]
    fn every_stable_id_has_its_tool() {
        for spec in TOOLS {
            assert!(Tool::from_id(spec.id).is_some(), "{}", spec.id);
        }
        assert_eq!(Tool::from_id("plugin:notes/main"), None);
    }
}
