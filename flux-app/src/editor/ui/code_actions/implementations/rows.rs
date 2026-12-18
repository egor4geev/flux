//! The rows: grouped by kind, sorted, matched by speed search, the line between groups.

use flux_lsp::LanguageServer;
use flux_lsp::lsp_types::CodeActionOrCommand;
use gpui::SharedString;

use crate::editor::ui::code_actions::{Group, Row, RowAction};

/// The rows of one server's answer, in its order.
pub(in crate::editor::ui::code_actions) fn rows_of(
    server: &LanguageServer,
    items: Vec<CodeActionOrCommand>,
) -> Vec<Row> {
    items
        .into_iter()
        .map(|item| {
            let (title, group, disabled) = match &item {
                CodeActionOrCommand::Command(command) => {
                    (command.title.clone(), Group::Other, None)
                }
                CodeActionOrCommand::CodeAction(action) => (
                    action.title.clone(),
                    Group::of(action.kind.as_ref(), action.is_preferred == Some(true)),
                    action
                        .disabled
                        .as_ref()
                        .map(|disabled| SharedString::from(disabled.reason.clone())),
                ),
            };
            Row {
                title: title.into(),
                group,
                disabled,
                action: RowAction::Lsp {
                    server: server.clone(),
                    item: Box::new(item),
                },
                arrived: None,
            }
        })
        .collect()
}

/// Rows by group, the servers' order within a group (a stable sort); disabled ones after the
/// enabled ones of their group. Returns where each row was: `order[new] == old`.
pub(in crate::editor::ui::code_actions) fn sort_rows(rows: &mut Vec<Row>) -> Vec<usize> {
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by(|&a, &b| {
        let (a, b) = (&rows[a], &rows[b]);
        a.group
            .cmp(&b.group)
            .then_with(|| a.disabled.is_some().cmp(&b.disabled.is_some()))
    });
    let mut taken: Vec<Option<Row>> = rows.drain(..).map(Some).collect();
    rows.extend(
        order
            .iter()
            .filter_map(|&old| taken.get_mut(old).and_then(Option::take)),
    );
    order
}

/// Speed search: the rows whose title has the query's characters in order (case-insensitive).
pub(crate) fn matches(title: &str, query: &str) -> bool {
    let mut title = title.chars().flat_map(char::to_lowercase);
    query
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|c| !c.is_whitespace())
        .all(|wanted| title.any(|c| c == wanted))
}

/// A line goes between Claude's rows and the servers'.
pub(in crate::editor::ui::code_actions) fn is_divided(above: Group, below: Group) -> bool {
    (above == Group::Claude) != (below == Group::Claude)
}

/// Sorting for tests: rows' titles in display order.
#[cfg(test)]
fn titles(rows: &[Row]) -> Vec<&str> {
    rows.iter().map(|row| row.title.as_ref()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::ui::code_actions::ShowContextActions;

    #[test]
    fn fixes_come_first_disabled_last_in_their_group() {
        // `rows_of` needs a server handle; the sort works on the groups alone.
        let make = |title: &str, group, disabled: bool| Row {
            title: SharedString::from(title.to_string()),
            group,
            disabled: disabled.then(|| SharedString::from("no")),
            action: RowAction::Dispatch(Box::new(ShowContextActions)),
            arrived: None,
        };
        let mut rows = vec![
            make("Extract into function", Group::Refactor, true),
            make("Inline variable", Group::Refactor, false),
            make("Organize imports", Group::Source, false),
            make("Fix with Claude", Group::Claude, false),
            make("Import HashMap", Group::QuickFix, false),
            make("Add missing match arms", Group::PreferredFix, false),
        ];
        sort_rows(&mut rows);
        assert_eq!(
            titles(&rows),
            [
                "Add missing match arms",
                "Import HashMap",
                "Inline variable",
                "Extract into function",
                "Organize imports",
                "Fix with Claude",
            ]
        );
    }

    #[test]
    fn speed_search_takes_the_letters_in_order() {
        assert!(matches("Add missing match arms", "amm"));
        assert!(matches("Add missing match arms", "MATCH"));
        assert!(matches("Import `HashMap`", "hash map"));
        assert!(!matches("Inline variable", "xyz"));
        assert!(matches("Anything", ""));
        assert!(matches("Исправить с Claude", "испр"));
    }
}
