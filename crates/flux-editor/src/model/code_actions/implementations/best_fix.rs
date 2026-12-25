//! The one fix a problem's popup offers by name.

use flux_lsp::lsp_types::{CodeActionKind, CodeActionOrCommand};

use crate::model::code_actions::Group;

/// The fix the server prefers, otherwise its first quick fix; not one it can't apply here.
pub fn best_fix(items: Vec<CodeActionOrCommand>) -> Option<CodeActionOrCommand> {
    let group = |kind: Option<&CodeActionKind>, preferred| match Group::of(kind, preferred) {
        group @ (Group::PreferredFix | Group::QuickFix) => Some(group),
        _ => None,
    };
    items
        .into_iter()
        .filter_map(|item| {
            let CodeActionOrCommand::CodeAction(action) = &item else {
                return None;
            };
            if action.disabled.is_some() {
                return None;
            }
            let group = group(action.kind.as_ref(), action.is_preferred == Some(true))?;
            Some((group, item))
        })
        // The first of equals.
        .min_by_key(|(group, _)| *group)
        .map(|(_, item)| item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_lsp::lsp_types::{CodeAction, CodeActionDisabled, Command};

    fn action(title: &str, kind: &str, preferred: bool) -> CodeAction {
        CodeAction {
            title: title.to_string(),
            kind: Some(CodeActionKind::from(kind.to_string())),
            is_preferred: Some(preferred),
            ..Default::default()
        }
    }

    fn best(actions: &[CodeAction]) -> Option<String> {
        let items = actions.iter().cloned().map(CodeActionOrCommand::CodeAction);
        best_fix(items.collect()).map(|item| match item {
            CodeActionOrCommand::CodeAction(action) => action.title,
            CodeActionOrCommand::Command(command) => command.title,
        })
    }

    #[test]
    fn the_preferred_fix_goes_before_the_first() {
        let import = action("Import Color", "quickfix", false);
        let replace = action("Replace with hex", "quickfix", true);
        let extract = action("Extract into function", "refactor.extract", true);
        let found = |title: &str| Some(title.to_string());
        assert_eq!(
            best(&[extract.clone(), import.clone(), replace.clone()]),
            found("Replace with hex")
        );
        assert_eq!(
            best(&[import.clone(), action("Add a field", "quickfix", false)]),
            found("Import Color")
        );
        // A refactoring is not a fix, a fix that can't be applied is not offered.
        let disabled = CodeAction {
            disabled: Some(CodeActionDisabled {
                reason: "no".to_string(),
            }),
            ..replace
        };
        assert_eq!(best(&[disabled, extract]), None);
        let command = CodeActionOrCommand::Command(Command::default());
        assert!(best_fix(vec![command]).is_none());
    }
}
