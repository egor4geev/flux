use lsp_types::Uri;

use crate::api::PulledReport;

/// An answer to `textDocument/diagnostic`: the document's report, if any (a partial result has
/// none), and those of related files the server checked with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Pulled {
    pub report: Option<PulledReport>,
    pub related: Vec<(Uri, PulledReport)>,
}
