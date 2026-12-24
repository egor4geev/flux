use gpui::App;

use crate::agents::actions::{self, Ask};
use crate::base::context_menu::ContextMenu;
use crate::base::icons::{self, IconName};
use crate::base::theme::UiColors;
use crate::editor::{self, Editor};
use crate::frame::model::editor_menu::{
    CopyAbsolutePath, CopyFileName, CopyPathFromRoot, CopyReference, Facts, Group, OpenInTerminal,
    RevealInFinder,
};
use crate::i18n::{tr, trf};

fn groups(facts: &Facts) -> Vec<Group> {
    if facts.message || !facts.file {
        return vec![Group::Clipboard];
    }
    let mut groups = Vec::new();
    if !facts.read_only {
        groups.push(Group::ContextActions);
    }
    groups.extend([Group::Clipboard, Group::CopyPath, Group::Code]);
    if !facts.read_only {
        groups.push(Group::Reformat);
    }
    if facts.claude {
        groups.push(Group::Claude);
    }
    if facts.tracked {
        groups.push(Group::Git);
    }
    groups.push(Group::OpenIn);
    groups
}

pub(in crate::frame::model::editor_menu) fn facts(
    editor: &Editor,
    ways: (bool, bool),
    cx: &App,
) -> Facts {
    let text = editor.document().text();
    let head = editor
        .document()
        .selection()
        .primary()
        .head
        .min(text.len_chars());
    let line = text.char_to_line(head) as u32;
    let file = editor.document().path().is_some();
    let default_factory = crate::base::agent_registry::default_enabled_factory(cx);
    let default_agent = default_factory.as_ref().map(|f| f.descriptor().clone());
    let default_id = default_agent.as_ref().map(|d| d.id.as_str());
    let other_agents: Vec<flux_agent::AgentDescriptor> =
        crate::base::agent_registry::enabled_factories(cx)
            .into_iter()
            .filter(|f| Some(f.descriptor().id.as_str()) != default_id)
            .map(|f| f.descriptor().clone())
            .collect();
    Facts {
        selection: editor
            .document()
            .selection()
            .ranges()
            .iter()
            .any(|range| range.from() != range.to()),
        read_only: editor.is_read_only(),
        message: editor.is_message(),
        file,
        claude: file,
        ways,
        default_agent,
        other_agents,
        problems: !actions::problems_here(editor).is_empty(),
        tracked: editor.is_tracked_in_git(),
        change_at_caret: editor.has_git_change_at_line(line),
        soft_wrap: editor
            .can_toggle_soft_wrap()
            .then(|| editor.soft_wrap_wanted(cx)),
    }
}

pub(crate) fn build(mut menu: ContextMenu, facts: &Facts, ui: UiColors) -> ContextMenu {
    for group in groups(facts) {
        menu = match group {
            Group::ContextActions => menu
                .entry(
                    tr("Show Context Actions"),
                    crate::editor::code_actions::ShowContextActions,
                )
                .icon(IconName::Bulb),
            Group::Clipboard => {
                if facts.selection && !facts.read_only {
                    menu = menu.entry(tr("Cut"), editor::Cut);
                }
                if facts.selection {
                    menu = menu.entry(tr("Copy"), editor::Copy).icon(IconName::Copy);
                }
                if !facts.read_only {
                    menu = menu.entry(tr("Paste"), editor::Paste);
                }
                menu
            }
            Group::CopyPath => menu.submenu(tr("Copy Path/Reference"), |copy| {
                copy.entry(tr("Absolute Path"), CopyAbsolutePath)
                    .entry(tr("Path From Project Root"), CopyPathFromRoot)
                    .entry(tr("File Name"), CopyFileName)
                    .separator()
                    .entry(tr("Reference"), CopyReference)
            }),
            Group::Code => {
                menu = menu
                    .entry(tr("Find Usages"), editor::navigation::FindUsages)
                    .icon(IconName::Search);
                if !facts.read_only {
                    menu = menu.submenu(tr("Refactor"), |refactor| {
                        refactor
                            .entry(tr("Rename…"), editor::navigation::RenameSymbol)
                            .icon(IconName::Pencil)
                    });
                }
                menu.submenu(tr("Go To"), |go| {
                    go.entry(
                        tr("Declaration or Usages"),
                        editor::navigation::GoToDefinition,
                    )
                    .entry(tr("Line…"), crate::editor::go_to_line::Toggle)
                    .separator()
                    .entry_if(facts.ways.0, tr("Back"), editor::navigation::NavigateBack)
                    .entry_if(
                        facts.ways.1,
                        tr("Forward"),
                        editor::navigation::NavigateForward,
                    )
                })
            }
            Group::Reformat => menu.entry(tr("Reformat Code"), editor::navigation::ReformatCode),
            Group::Claude => agent_entry(menu, facts, ui),
            Group::Git => menu.icon_submenu("Git", IconName::Branch, |git| {
                git.entry(tr("Annotate with Git Blame"), crate::git::Annotate)
                    .entry(tr("Show Diff"), crate::git::ShowDiff)
                    .separator()
                    .entry(tr("Show History"), crate::git::ShowFileHistory)
                    .entry_if(
                        facts.selection,
                        tr("Show History for Selection"),
                        crate::git::ShowSelectionHistory,
                    )
                    .separator()
                    .entry_if(
                        facts.change_at_caret && !facts.read_only,
                        tr("Rollback Lines"),
                        crate::editor::git_gutter::RollbackLines,
                    )
            }),
            Group::OpenIn => menu.submenu(tr("Open In"), |open| {
                open.entry(tr("Finder"), RevealInFinder)
                    .icon(IconName::FolderOpen)
                    .entry(tr("Terminal"), OpenInTerminal)
                    .icon(IconName::Terminal)
            }),
        };
        // Groups as JetBrains separates them: the clipboard with Copy Path, the code actions with
        // Reformat Code, Git with Open In.
        let separated = match group {
            Group::Clipboard | Group::Git => false,
            Group::Code => facts.read_only,
            _ => true,
        };
        if separated {
            menu = menu.separator();
        }
    }
    // Soft-Wrap, a switch (JetBrains: View → Active Editor → Soft-Wrap).
    if let Some(on) = facts.soft_wrap {
        menu =
            menu.separator()
                .check_entry(tr("Soft-Wrap"), on, crate::editor::wrap::ToggleSoftWrap);
    }
    menu
}

/// The default agent with what it can be asked here, or the way to connect one.
fn agent_entry(menu: ContextMenu, facts: &Facts, ui: UiColors) -> ContextMenu {
    match &facts.default_agent {
        Some(default) => {
            let glyph = icons::agent_icon_name(&default.icon);
            let brand = icons::agent_brand_color(default, ui);
            let others = facts.other_agents.clone();
            menu.submenu_with_icon(default.name.clone(), glyph, brand, move |mut sub| {
                for ask in [
                    Ask::Explain,
                    Ask::Fix,
                    Ask::FindProblems,
                    Ask::WriteTests,
                    Ask::Document,
                ] {
                    let enabled = ask != Ask::Fix || facts.problems;
                    sub = sub.boxed_entry_if(
                        enabled,
                        actions::short_label_of(ask),
                        actions::action_of(ask),
                    );
                }
                let send = if facts.selection {
                    tr("Send Selection")
                } else {
                    tr("Send File")
                };
                sub = sub
                    .separator()
                    .entry(send, crate::agents::AddSelectionToClaude)
                    .icon(IconName::Send);
                if !others.is_empty() {
                    sub = sub.separator();
                    for other in others {
                        sub = sub.entry_with_icon(
                            trf("Run in {0}…", &[&other.name]),
                            icons::agent_icon_name(&other.icon),
                            icons::agent_brand_color(&other, ui),
                            actions::SendSelectionToAgent(other.id.to_string()),
                        );
                    }
                }
                sub.separator()
                    .entry(tr("Other Actions…"), crate::search::command_palette::Toggle)
                    .icon(IconName::Command)
            })
        }
        None => menu.entry_with_icon(
            tr("Connect an agent…"),
            IconName::Agents,
            ui.text_muted,
            crate::agents::OpenSettings,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_gets_every_group_in_the_order_of_jetbrains() {
        let file = Facts {
            file: true,
            claude: true,
            tracked: true,
            ..Facts::default()
        };
        assert_eq!(
            groups(&file),
            [
                Group::ContextActions,
                Group::Clipboard,
                Group::CopyPath,
                Group::Code,
                Group::Reformat,
                Group::Claude,
                Group::Git,
                Group::OpenIn,
            ]
        );
    }

    #[test]
    fn read_only_untracked_and_message_editors_get_what_applies() {
        let read_only = Facts {
            file: true,
            read_only: true,
            ..Facts::default()
        };
        assert_eq!(
            groups(&read_only),
            [
                Group::Clipboard,
                Group::CopyPath,
                Group::Code,
                Group::OpenIn
            ]
        );
        let message = Facts {
            message: true,
            ..Facts::default()
        };
        assert_eq!(groups(&message), [Group::Clipboard]);
        let untitled = Facts::default();
        assert_eq!(groups(&untitled), [Group::Clipboard]);
    }
}
