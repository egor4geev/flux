use flux_lsp::lsp_types;

use crate::agents::model::tools::{Problem, cut, origin};
use crate::editor::diagnostics::Severity;

impl Problem {
    pub fn from_lsp(diagnostic: &lsp_types::Diagnostic) -> Problem {
        Problem {
            line: diagnostic.range.start.line as usize + 1,
            column: diagnostic.range.start.character as usize + 1,
            severity: match diagnostic.severity {
                Some(lsp_types::DiagnosticSeverity::WARNING) => Severity::Warning,
                Some(lsp_types::DiagnosticSeverity::INFORMATION) => Severity::Info,
                Some(lsp_types::DiagnosticSeverity::HINT) => Severity::Hint,
                _ => Severity::Error,
            },
            message: diagnostic.message.clone(),
            origin: origin(
                diagnostic.source.as_deref(),
                diagnostic.code.as_ref().map(|code| match code {
                    lsp_types::NumberOrString::Number(n) => n.to_string(),
                    lsp_types::NumberOrString::String(s) => s.clone(),
                }),
            ),
        }
    }

    pub fn severity(&self) -> Severity {
        self.severity
    }

    pub(in crate::agents::model::tools) fn line(&self) -> String {
        let severity = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
            Severity::Hint => "hint",
        };
        let message = self.message.lines().collect::<Vec<_>>().join(" ");
        match &self.origin {
            Some(origin) => format!(
                "{}:{} {severity}: {} [{origin}]",
                self.line,
                self.column,
                cut(&message, 400)
            ),
            None => format!(
                "{}:{} {severity}: {}",
                self.line,
                self.column,
                cut(&message, 400)
            ),
        }
    }
}
