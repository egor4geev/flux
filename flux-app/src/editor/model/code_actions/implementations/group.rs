use flux_lsp::lsp_types::CodeActionKind;

use crate::editor::model::code_actions::Group;

impl Group {
    /// The group of a code action by its kind (`quickfix`, `refactor.extract`, `source.fixAll`…).
    pub(crate) fn of(kind: Option<&CodeActionKind>, preferred: bool) -> Group {
        let kind = kind.map(|kind| kind.as_str()).unwrap_or_default();
        let is = |base: &str| kind == base || kind.starts_with(&format!("{base}."));
        if is("quickfix") {
            if preferred {
                Group::PreferredFix
            } else {
                Group::QuickFix
            }
        } else if is("refactor") {
            Group::Refactor
        } else if is("source") {
            Group::Source
        } else if preferred {
            // No kind, but preferred: a fix in all but name.
            Group::QuickFix
        } else {
            Group::Other
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_follow_the_kinds() {
        let kind = |k: &str| Some(CodeActionKind::from(k.to_string()));
        assert_eq!(
            Group::of(kind("quickfix").as_ref(), true),
            Group::PreferredFix
        );
        assert_eq!(Group::of(kind("quickfix").as_ref(), false), Group::QuickFix);
        assert_eq!(
            Group::of(kind("refactor.extract").as_ref(), false),
            Group::Refactor
        );
        assert_eq!(
            Group::of(kind("source.organizeImports").as_ref(), false),
            Group::Source
        );
        assert_eq!(Group::of(kind("sourcery").as_ref(), false), Group::Other);
        assert_eq!(Group::of(None, true), Group::QuickFix);
        assert_eq!(Group::of(None, false), Group::Other);
    }
}
