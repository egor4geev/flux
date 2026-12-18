use flux_core::Rope;
use flux_lsp::Lines;
use flux_lsp::lsp_types::{CompletionItem, CompletionTextEdit, InsertTextFormat, InsertTextMode};

use crate::editor::ui::completion::ItemEdit;

impl ItemEdit {
    pub(in crate::editor::ui::completion) fn new(
        item: &CompletionItem,
        request_text: &Rope,
    ) -> Self {
        let lines = Lines::new(request_text);
        let (insert, replace, text) = match &item.text_edit {
            Some(CompletionTextEdit::Edit(edit)) => {
                let range = lines.range_from_lsp(edit.range);
                (Some(range.clone()), Some(range), edit.new_text.clone())
            }
            Some(CompletionTextEdit::InsertAndReplace(edit)) => (
                Some(lines.range_from_lsp(edit.insert)),
                Some(lines.range_from_lsp(edit.replace)),
                edit.new_text.clone(),
            ),
            None => (
                None,
                None,
                item.insert_text
                    .clone()
                    .unwrap_or_else(|| item.label.clone()),
            ),
        };
        Self {
            insert,
            replace,
            text,
            snippet: item.insert_text_format == Some(InsertTextFormat::SNIPPET),
            adjust_indentation: item.insert_text_mode != Some(InsertTextMode::AS_IS),
        }
    }
}
