use crate::editor::model::diagnostics::Diagnostic;

impl Diagnostic {
    /// One line for the status bar: "Error: mismatched types (rustc E0308)".
    pub fn summary(&self) -> String {
        let message = self.message.lines().next().unwrap_or_default();
        let origin = [self.source.as_deref(), self.code.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
        if origin.is_empty() {
            format!("{}: {message}", self.severity.label())
        } else {
            format!("{}: {message} ({origin})", self.severity.label())
        }
    }
}
