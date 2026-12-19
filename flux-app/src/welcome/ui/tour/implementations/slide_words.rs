use gpui::App;

use crate::base::components as ui;
use crate::editor::{code_actions, navigation};
use crate::i18n::{tr, trf};
use crate::project::file_tree;
use crate::search::{command_palette, file_finder, project_search, quick_switch};
use crate::terminal::actions::{HidePanel, TogglePanel};
use crate::welcome::ui::guide::Tour;
use crate::welcome::ui::tour::Copy;
use crate::{agents, git};

pub(in crate::welcome::ui::tour) fn copy(tour: Tour, cx: &App) -> Copy {
    match tour {
        Tour::Search => Copy {
            title: tr("Everything from the Keyboard"),
            lead: tr(
                "A file, a line in the project, a command, a theme — all found from the keyboard. Every action that has keys shows them.",
            )
            .into(),
            keys: vec![
                (Box::new(file_finder::Toggle), tr("Find File")),
                (Box::new(project_search::Toggle), tr("Find in Files")),
                (Box::new(command_palette::Toggle), tr("Command Palette")),
                (Box::new(quick_switch::Toggle), tr("Theme, Look and Language")),
            ],
            done: tr("{0} opens the file search in any Flux window."),
        },
        Tour::Code => Copy {
            title: tr("Flux Understands Your Code"),
            lead: tr(
                "Flux installs and runs the language servers itself: problems as you type, completion, going to a definition, renaming across the project.",
            )
            .into(),
            keys: vec![
                (Box::new(navigation::GoToDefinition), tr("Go To Definition")),
                (Box::new(navigation::FindUsages), tr("Find Usages")),
                (Box::new(navigation::RenameSymbol), tr("Rename")),
                (Box::new(code_actions::ShowContextActions), tr("Fixes and Actions")),
            ],
            done: tr("{0} shows the fixes and actions at the caret."),
        },
        Tour::Git => Copy {
            title: tr("Version Control in Windows"),
            lead: tr(
                "Committing in parts, branches, the log with its graph, stash, rebase, conflicts and annotations — in Flux's windows, without a terminal.",
            )
            .into(),
            keys: vec![
                (Box::new(git::Commit), tr("Commit")),
                (Box::new(git::Push), tr("Push")),
                (Box::new(git::UpdateProject), tr("Update Project")),
                (Box::new(git::Branches), tr("Branches")),
            ],
            done: tr("{0} opens the commit window with the focus in the message."),
        },
        Tour::Claude => Copy {
            title: tr("Agents Beside Your Code"),
            lead: tr(
                "Sessions in tabs, edits as cards with their diff, and at the end of a turn — a summary with review and rollback. Subagents are seen live.",
            )
            .into(),
            keys: vec![
                (Box::new(agents::ToggleClaude), tr("Open the Chat")),
                (
                    Box::new(agents::AddSelectionToClaude),
                    tr("Selection to the Chat"),
                ),
                (
                    Box::new(code_actions::ShowContextActions),
                    tr("Fix with Agent"),
                ),
            ],
            done: tr("{0} opens the chat, and takes you back to the editor."),
        },
        Tour::Windows => Copy {
            title: tr("Tool Windows"),
            lead: match ui::shortcut_for(&HidePanel, cx) {
                Some(hide) => trf(
                    "On the left is the strip of tool windows: the project, the commit, search, the terminal, version control. Each opens and hides with its keys; {0} hides the one you're in.",
                    &[&hide],
                )
                .into(),
                None => tr(
                    "On the left is the strip of tool windows: the project, the commit, search, the terminal, version control. Each opens and hides with its keys.",
                )
                .into(),
            },
            keys: vec![
                (Box::new(file_tree::ToggleOpen), tr("Project")),
                (Box::new(git::ToggleCommitWindow), tr("Commit")),
                (Box::new(TogglePanel), tr("Terminal")),
                (Box::new(git::ToggleGitWindow), tr("Git")),
            ],
            done: tr("{0} opens and hides the project tree."),
        },
    }
}
