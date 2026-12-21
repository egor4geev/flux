use flux_lsp::lsp_types::CompletionItem;

use flux_base::markdown::Block;

pub struct Item {
    pub(crate) lsp: CompletionItem,
    /// The [`Source`] it came from: resolved and applied by that server.
    ///
    /// [`Source`]: crate::model::completion::structs::source::Source
    pub(crate) source: usize,
    /// Resolved, or nothing to resolve: documentation and edits are final.
    pub(crate) resolved: bool,
    /// Start of the item's edit in the request's text: the item is filtered by the text from there
    /// to the cursor.
    pub(in crate::model::completion) edit_start: Option<usize>,
    /// The documentation as blocks, once prepared for the side panel.
    pub(crate) docs: Option<Vec<Block>>,
}
