use gpui::Hsla;

use crate::base::theme::UiColors;
use crate::editor::model::diagnostics::Severity;
use crate::i18n::tr;

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Error => tr("Error"),
            Severity::Warning => tr("Warning"),
            Severity::Info => tr("Info"),
            Severity::Hint => tr("Hint"),
        }
    }

    /// The color of the underline and the line number; hints are not drawn.
    pub fn color(self, ui: &UiColors) -> Option<Hsla> {
        match self {
            Severity::Error => Some(ui.error),
            Severity::Warning => Some(ui.warning),
            Severity::Info => Some(ui.info),
            Severity::Hint => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::model::diagnostics::from_lsp;
    use flux_core::Rope;
    use flux_lsp::lsp_types::{self, DiagnosticSeverity, NumberOrString};

    #[test]
    fn server_diagnostics_convert_to_char_positions() {
        let text = Rope::from("fn main() {\n    let x: u32 = \"a\";\n}\n");
        let lsp = lsp_types::Diagnostic {
            range: lsp_types::Range::new(
                lsp_types::Position::new(1, 17),
                lsp_types::Position::new(1, 20),
            ),
            severity: Some(DiagnosticSeverity::ERROR),
            code: Some(NumberOrString::String("E0308".into())),
            source: Some("rustc".into()),
            message: "mismatched types".into(),
            ..Default::default()
        };
        let converted = from_lsp(&text, &[lsp]);
        assert_eq!(converted.len(), 1);
        let d = &converted[0];
        assert_eq!(text.slice(d.range.clone()).to_string(), "\"a\"");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(d.code.as_deref(), Some("E0308"));
    }
}
