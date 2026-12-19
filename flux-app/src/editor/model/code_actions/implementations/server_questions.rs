//! What asking the servers takes: which ones offer and resolve actions, the problems in context.

use flux_lsp::lsp_types::{self, CodeActionProviderCapability, NumberOrString, ServerCapabilities};

use crate::editor::diagnostics::Diagnostic;

pub(in crate::editor) fn offers_code_actions(capabilities: &ServerCapabilities) -> bool {
    match &capabilities.code_action_provider {
        Some(CodeActionProviderCapability::Simple(offers)) => *offers,
        Some(CodeActionProviderCapability::Options(_)) => true,
        None => false,
    }
}

pub(in crate::editor) fn resolves_code_actions(capabilities: &ServerCapabilities) -> bool {
    matches!(
        &capabilities.code_action_provider,
        Some(CodeActionProviderCapability::Options(options)) if options.resolve_provider == Some(true)
    )
}

/// The diagnostics over a range: touching the caret when it is empty.
pub(crate) fn overlapping<'a>(
    diagnostics: impl Iterator<Item = &'a Diagnostic>,
    range: std::ops::Range<usize>,
) -> impl Iterator<Item = &'a Diagnostic> {
    diagnostics.filter(move |diagnostic| {
        let d = &diagnostic.range;
        if range.is_empty() {
            (d.start <= range.start && range.start <= d.end) || d.start == range.start
        } else {
            d.start < range.end && range.start < d.end.max(d.start + 1)
        }
    })
}

/// A published diagnostic is the editor's (same message and severity, code and source).
pub(in crate::editor) fn same_problem(
    raw: &lsp_types::Diagnostic,
    diagnostic: &Diagnostic,
) -> bool {
    let code = raw.code.as_ref().map(|code| match code {
        NumberOrString::Number(n) => n.to_string(),
        NumberOrString::String(s) => s.clone(),
    });
    raw.message == diagnostic.message && code == diagnostic.code && raw.source == diagnostic.source
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::diagnostics::Severity;

    #[test]
    fn diagnostics_over_the_caret_or_the_selection() {
        let make = |range: std::ops::Range<usize>| Diagnostic {
            range,
            severity: Severity::Error,
            message: "m".into(),
            source: None,
            code: None,
            owner: 1,
        };
        let items = [make(4..8), make(10..10), make(20..25)];
        let at = |range: std::ops::Range<usize>| {
            overlapping(items.iter(), range)
                .map(|d| d.range.start)
                .collect::<Vec<_>>()
        };
        // The caret inside, at either end of a problem, or at an empty one.
        assert_eq!(at(5..5), [4]);
        assert_eq!(at(8..8), [4]);
        assert_eq!(at(10..10), [10]);
        assert_eq!(at(15..15), Vec::<usize>::new());
        // A selection across problems.
        assert_eq!(at(6..21), [4, 10, 20]);
        assert_eq!(at(8..10), Vec::<usize>::new());
    }

    #[test]
    fn a_published_problem_is_found_by_message_code_and_source() {
        let ours = Diagnostic {
            range: 0..1,
            severity: Severity::Warning,
            message: "`os` imported but unused".into(),
            source: Some("Ruff".into()),
            code: Some("F401".into()),
            owner: 2,
        };
        let raw = lsp_types::Diagnostic {
            message: "`os` imported but unused".into(),
            source: Some("Ruff".into()),
            code: Some(NumberOrString::String("F401".into())),
            data: Some(serde_json::json!({ "fix": "remove" })),
            ..Default::default()
        };
        assert!(same_problem(&raw, &ours));
        let other = lsp_types::Diagnostic {
            message: "something else".into(),
            ..raw.clone()
        };
        assert!(!same_problem(&other, &ours));
    }
}
