use flux_lsp::lsp_types::CompletionItem;

use crate::base::markdown::Block;

pub(in crate::editor) struct Item {
    pub(in crate::editor) lsp: CompletionItem,
    /// The [`Source`] it came from: resolved and applied by that server.
    ///
    /// [`Source`]: crate::editor::model::completion::structs::source::Source
    pub(in crate::editor) source: usize,
    /// Resolved, or nothing to resolve: documentation and edits are final.
    pub(in crate::editor) resolved: bool,
    /// Start of the item's edit in the request's text: the item is filtered by the text from there
    /// to the cursor.
    pub(in crate::editor::model::completion) edit_start: Option<usize>,
    /// The documentation as blocks, once prepared for the side panel.
    pub(in crate::editor) docs: Option<Vec<Block>>,
}
