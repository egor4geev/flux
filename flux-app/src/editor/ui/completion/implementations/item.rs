use flux_lsp::Lines;
use flux_lsp::lsp_types::{CompletionItem, CompletionItemTag, CompletionTextEdit};

use crate::editor::ui::completion::Item;

impl Item {
    pub(in crate::editor::ui::completion) fn new(
        lsp: CompletionItem,
        source: usize,
        lines: &Lines,
        resolved: bool,
    ) -> Self {
        let edit_start = lsp.text_edit.as_ref().map(|edit| {
            let range = match edit {
                CompletionTextEdit::Edit(edit) => edit.range,
                CompletionTextEdit::InsertAndReplace(edit) => edit.insert,
            };
            lines.from_lsp(range.start)
        });
        Self {
            lsp,
            source,
            resolved,
            edit_start,
            docs: None,
        }
    }

    pub(in crate::editor::ui::completion) fn filter_text(&self) -> &str {
        self.lsp.filter_text.as_deref().unwrap_or(&self.lsp.label)
    }

    pub(in crate::editor::ui::completion) fn sort_text(&self) -> &str {
        self.lsp.sort_text.as_deref().unwrap_or(&self.lsp.label)
    }

    /// The row's text on the right: the label's description, otherwise the detail (first line).
    pub(in crate::editor::ui::completion) fn description(&self) -> Option<String> {
        self.lsp
            .label_details
            .as_ref()
            .and_then(|details| details.description.as_deref())
            .or(self.lsp.detail.as_deref())
            .and_then(|text| text.lines().next())
            .filter(|text| !text.is_empty())
            .map(str::to_string)
    }

    pub(in crate::editor::ui::completion) fn deprecated(&self) -> bool {
        self.lsp.deprecated == Some(true)
            || self
                .lsp
                .tags
                .as_ref()
                .is_some_and(|tags| tags.contains(&CompletionItemTag::DEPRECATED))
    }
}
