use crate::welcome::ui::shortcuts::Group;

/// The groups, in the order of the tour: find, the code, version control, the windows. The widths
/// make room for the longest Russian label of each column, and the four fit side by side at 100 %.
pub(in crate::welcome::ui::shortcuts) fn groups() -> Vec<Group> {
    vec![
        Group {
            title: "Find",
            width: 232.,
            keys: vec![
                (Box::new(crate::search::file_finder::Toggle), "Find File"),
                (
                    Box::new(crate::search::project_search::Toggle),
                    "Find in Files",
                ),
                (
                    Box::new(crate::search::command_palette::Toggle),
                    "Command Palette",
                ),
                (
                    Box::new(crate::search::quick_switch::Toggle),
                    "Quick Switch",
                ),
            ],
        },
        Group {
            title: "Code",
            width: 232.,
            keys: vec![
                (
                    Box::new(crate::editor::navigation::GoToDefinition),
                    "Go To Definition",
                ),
                (
                    Box::new(crate::editor::navigation::FindUsages),
                    "Find Usages",
                ),
                (Box::new(crate::editor::navigation::RenameSymbol), "Rename"),
                (
                    Box::new(crate::editor::code_actions::ShowContextActions),
                    "Context Actions",
                ),
            ],
        },
        Group {
            title: "Version Control",
            width: 190.,
            keys: vec![
                (Box::new(crate::git::Commit), "Commit"),
                (Box::new(crate::git::Push), "Push"),
                (Box::new(crate::git::UpdateProject), "Update Project"),
                (Box::new(crate::git::Branches), "Branches"),
            ],
        },
        Group {
            title: "Windows",
            width: 190.,
            keys: vec![
                (Box::new(crate::project::file_tree::ToggleOpen), "Project"),
                (Box::new(crate::terminal::actions::TogglePanel), "Terminal"),
                (Box::new(crate::git::ToggleGitWindow), "Git"),
                (Box::new(crate::agents::ToggleClaude), "Agents"),
            ],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_group_has_four_commands() {
        for group in groups() {
            assert_eq!(group.keys.len(), 4, "{}", group.title);
        }
    }
}
