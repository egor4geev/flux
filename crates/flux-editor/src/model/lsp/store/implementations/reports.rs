//! What the servers told of the files' problems, for those who ask without a document.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use flux_lsp::lsp_types;
use gpui::{App, Context, WeakEntity};

use crate::api::DiagnosticsChanged;
use crate::diagnostics::Problem;
use crate::model::lsp::store::{FileReport, LspStore, Status};

impl LspStore {
    /// What `server_id` last told of `path`, as it sent it.
    pub fn reported(&self, server_id: u64, path: &Path) -> Vec<&lsp_types::Diagnostic> {
        self.servers
            .iter()
            .filter(|server| server.id == server_id)
            .filter_map(|server| server.reports.get(path))
            .flat_map(FileReport::iter)
            .collect()
    }

    /// Every file the servers told of: the path, the server's name, the diagnostics as sent. An
    /// open document has its own, for its current text ([`Editor::diagnostics`]).
    ///
    /// [`Editor::diagnostics`]: crate::Editor::diagnostics
    pub fn reported_files(&self) -> Vec<(PathBuf, String, Vec<lsp_types::Diagnostic>)> {
        let mut files: Vec<_> = self
            .servers
            .iter()
            .flat_map(|server| {
                server.reports.iter().map(|(path, report)| {
                    let diagnostics = report.iter().cloned().collect();
                    (path.clone(), server.key.name.clone(), diagnostics)
                })
            })
            .collect();
        files.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        files
    }

    /// What the servers told of a file no document shows; `None` — a document shows it and has its
    /// problems ([`Editor::diagnostics`]).
    ///
    /// [`Editor::diagnostics`]: crate::Editor::diagnostics
    pub fn closed_file_problems(&self, path: &Path, cx: &App) -> Option<Vec<Problem>> {
        let open = self
            .editors
            .iter()
            .filter_map(WeakEntity::upgrade)
            .any(|editor| editor.read(cx).document.path() == Some(path));
        (!open).then(|| {
            self.servers
                .iter()
                .filter_map(|server| server.reports.get(path))
                .flat_map(FileReport::iter)
                .map(Problem::published)
                .collect()
        })
    }

    /// Whether some server checks the project's code, or would.
    pub fn has_servers(&self) -> bool {
        self.servers
            .iter()
            .any(|server| server.status != Status::Unavailable)
    }

    /// The files are no longer open on the servers. What a server published of them stays: it takes
    /// it back itself if it wants to (LSP). What it answered goes: no one will ask again.
    pub(super) fn files_closed(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        let mut changed = Vec::new();
        for path in paths {
            for server in &mut self.servers {
                server.pulls.remove(path);
                let Some(report) = server.reports.get_mut(path) else {
                    continue;
                };
                report.pulled.clear();
                if report.is_empty() {
                    server.reports.remove(path);
                }
                changed.push(path.clone());
            }
        }
        changed.dedup();
        if !changed.is_empty() {
            cx.emit(DiagnosticsChanged(changed));
        }
    }

    /// Files changed on disk (`None` — anything may have): those that are gone have no problems,
    /// though the servers may take them back only at their next check.
    pub(super) fn forget_deleted(&mut self, paths: Option<&[PathBuf]>, cx: &mut Context<Self>) {
        let touched: Option<HashSet<&Path>> =
            paths.map(|paths| paths.iter().map(PathBuf::as_path).collect());
        let mut gone: Vec<PathBuf> = self
            .servers
            .iter()
            .flat_map(|server| server.reports.keys())
            .filter(|path| match &touched {
                Some(touched) => path.ancestors().any(|part| touched.contains(part)),
                None => true,
            })
            .filter(|path| !path.exists())
            .cloned()
            .collect();
        if gone.is_empty() {
            return;
        }
        gone.sort();
        gone.dedup();
        for server in &mut self.servers {
            server.reports.retain(|path, _| !gone.contains(path));
        }
        cx.emit(DiagnosticsChanged(gone));
    }
}
