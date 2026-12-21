//! The servers' diagnostics as problems: positions, severity, code; the known files.

use std::path::PathBuf;

use flux_core::Rope;
use flux_lsp::lsp_types::{self, DiagnosticSeverity, NumberOrString};
use gpui::{App, Entity};

use crate::editor::Editor;
use crate::editor::api::KnownFile;
use crate::editor::lsp::LspStore;
use crate::editor::model::diagnostics::{Diagnostic, Severity};

/// The files Flux knows problems of: every open document of the window (with problems or not —
/// the caller looks), then the files only the servers checked (several servers' publications of a
/// file together), in that order. Shared by Flux's tools for Claude and the plugin API.
pub(crate) fn known_files(
    editors: Vec<Entity<Editor>>,
    lsp: &Entity<LspStore>,
    cx: &App,
) -> Vec<(PathBuf, KnownFile)> {
    let mut files: Vec<(PathBuf, KnownFile)> = Vec::new();
    let mut open = Vec::new();
    for editor in editors {
        let Some(path) = editor.read(cx).document.path().map(PathBuf::from) else {
            continue;
        };
        open.push(crate::editor::navigation::canonical(&path));
        files.push((path, KnownFile::Open(editor)));
    }
    for (path, _, diagnostics) in lsp.read(cx).unopened_diagnostics() {
        if open.contains(&crate::editor::navigation::canonical(&path)) {
            continue;
        }
        let known = files.iter_mut().find_map(|(known, file)| match file {
            KnownFile::Published(list) if *known == path => Some(list),
            _ => None,
        });
        match known {
            Some(list) => list.extend(diagnostics),
            None => files.push((path, KnownFile::Published(diagnostics))),
        }
    }
    files
}

/// Server diagnostics → ours, positions in `text` (the document the server reported on).
pub fn from_lsp(text: &Rope, diagnostics: &[lsp_types::Diagnostic]) -> Vec<Diagnostic> {
    let lines = flux_lsp::position::Lines::new(text);
    diagnostics
        .iter()
        .map(|d| Diagnostic {
            range: lines.range_from_lsp(d.range),
            severity: severity_from_lsp(d),
            message: d.message.clone(),
            source: d.source.clone(),
            code: code_from_lsp(d),
            owner: 0,
        })
        .collect()
}

/// A server diagnostic's severity: without one it is up to the client; like VS Code, an error.
pub fn severity_from_lsp(diagnostic: &lsp_types::Diagnostic) -> Severity {
    match diagnostic.severity {
        Some(DiagnosticSeverity::WARNING) => Severity::Warning,
        Some(DiagnosticSeverity::INFORMATION) => Severity::Info,
        Some(DiagnosticSeverity::HINT) => Severity::Hint,
        _ => Severity::Error,
    }
}

/// A server diagnostic's code as text: "E0308", "6133".
pub fn code_from_lsp(diagnostic: &lsp_types::Diagnostic) -> Option<String> {
    diagnostic.code.as_ref().map(|code| match code {
        NumberOrString::Number(n) => n.to_string(),
        NumberOrString::String(s) => s.clone(),
    })
}
