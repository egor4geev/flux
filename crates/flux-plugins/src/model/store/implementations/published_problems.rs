//! The problems the plugins published, for the window's list of them.

use std::path::{Path, PathBuf};

use gpui::Context;

use crate::api::PluginStoreEvent;
use crate::editor::diagnostics::Problem;
use crate::editor::navigation::canonical;
use crate::model::store::PluginStore;

impl PluginStore {
    /// The problems the plugins published for a file (a canonical path) no document shows.
    pub fn closed_file_problems(&self, path: &Path) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (plugin, published) in &self.published {
            let source = self
                .plugin(plugin)
                .map_or(plugin.as_ref(), |state| state.name());
            let known = published.iter().find(|(known, _)| canonical(known) == path);
            if let Some((_, diagnostics)) = known {
                problems.extend(
                    diagnostics
                        .iter()
                        .map(|diagnostic| crate::calls::to_problem(diagnostic, source)),
                );
            }
        }
        problems
    }

    /// The files the plugins published problems for (canonical paths).
    pub fn files_with_problems(&self) -> Vec<PathBuf> {
        self.published
            .values()
            .flat_map(|files| files.keys())
            .map(|path| canonical(path))
            .collect()
    }

    /// A plugin published or took away its problems of `paths`: the window and the plugins hear of
    /// it.
    pub(super) fn problems_changed(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let changed = paths.iter().map(|path| canonical(path)).collect();
        cx.emit(PluginStoreEvent::ProblemsChanged(changed));
        self.diagnostics_changed(paths, cx);
    }
}
