use flux_lsp::lsp_types;

/// A file's problems as a server sent them (with `data`, the context of a code action). What it
/// publishes by itself and what it answers when asked (pull diagnostics, LSP 3.17) stand side by
/// side: rust-analyzer answers with its own analysis and publishes what `cargo check` found.
#[derive(Default)]
pub(in crate::model::lsp::store) struct FileReport {
    pub(in crate::model::lsp::store) published: Vec<lsp_types::Diagnostic>,
    pub(in crate::model::lsp::store) pulled: Vec<lsp_types::Diagnostic>,
}
