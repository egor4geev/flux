use flux_lsp::lsp_types::Diagnostic;

use crate::model::lsp::store::FileReport;

impl FileReport {
    pub(in crate::model::lsp::store) fn is_empty(&self) -> bool {
        self.published.is_empty() && self.pulled.is_empty()
    }

    /// The problems, each once: one both published and answered (one code, one place) is the
    /// published one, as in a document ([`Diagnostics`]).
    ///
    /// [`Diagnostics`]: crate::diagnostics::Diagnostics
    pub(in crate::model::lsp::store) fn iter(&self) -> impl Iterator<Item = &Diagnostic> {
        let repeated = |pulled: &Diagnostic| {
            pulled.code.is_some()
                && self
                    .published
                    .iter()
                    .any(|known| known.range == pulled.range && known.code == pulled.code)
        };
        self.published
            .iter()
            .chain(self.pulled.iter().filter(move |pulled| !repeated(pulled)))
    }
}
