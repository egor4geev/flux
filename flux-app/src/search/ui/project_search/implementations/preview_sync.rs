use std::path::PathBuf;

use flux_core::Document;
use gpui::{AppContext, Context, SharedString};

use crate::editor::Editor;
use crate::search::model::project_search::{Row, Status, preview_matches};
use crate::search::services::project_search::read_preview;
use crate::search::ui::project_search::{Preview, ProjectSearch};

impl ProjectSearch {
    /// The preview follows the selection: for the same file, only the matches and the position are
    /// updated; for another file, it is read in the background (the previous one stays visible
    /// while it is being read). With no selection the preview is removed, except during a search in
    /// progress, when a selection is about to appear.
    pub(in crate::search::ui::project_search) fn sync_preview(&mut self, cx: &mut Context<Self>) {
        self.show_preview(false, cx);
    }

    /// [`ProjectSearch::sync_preview`]; `glide` — the user moved the selection: within the file
    /// shown the preview glides to the next result (a file shown anew is there at once, and so is
    /// what follows typing).
    pub(in crate::search::ui::project_search) fn show_preview(
        &mut self,
        glide: bool,
        cx: &mut Context<Self>,
    ) {
        let (path, selected) = match self.selected_row() {
            Some(Row::Line { file, line }) => (self.results[file].path.clone(), Some((file, line))),
            // A file found by name: its beginning.
            Some(Row::NamedFile(hit)) => (PathBuf::from(&*self.named.hits[hit].path), None),
            // «N more files»: the preview stays as it was.
            Some(Row::MoreFiles) => return,
            _ => {
                if self.status != Status::Searching {
                    self.preview = Preview::default();
                }
                return;
            }
        };
        if let Some((shown, editor)) = &self.preview.shown
            && *shown == path
        {
            self.preview.loading = None;
            self.preview.message = None;
            let show = move |editor: &mut Editor, position, cx: &mut Context<Editor>| {
                if glide {
                    editor.glide_to_position(position, cx);
                } else {
                    editor.show_position(position, cx);
                }
            };
            let Some((file, line)) = selected else {
                editor.update(cx, |editor, cx| {
                    editor.clear_search_highlights(cx);
                    show(editor, 0, cx);
                });
                return;
            };
            let (matches, active) = preview_matches(&self.results[file], line);
            let document_line = self.results[file].lines[line].line;
            editor.update(cx, |editor, cx| {
                let ranges: Vec<_> = matches
                    .iter()
                    .map(|(line, columns)| {
                        editor.position(*line, columns.start)..editor.position(*line, columns.end)
                    })
                    .collect();
                // A line may have no matches (the window of a long line cut them off).
                let position = active
                    .and_then(|active| ranges.get(active))
                    .map_or_else(|| editor.position(document_line, 0), |r| r.start);
                editor.set_search_highlights(ranges, active, cx);
                show(editor, position, cx);
            });
            return;
        }
        let already = self.preview.loading.as_ref() == Some(&path)
            || self
                .preview
                .message
                .as_ref()
                .is_some_and(|(failed, _)| *failed == path);
        let Some(root) = self.root.clone().filter(|_| !already) else {
            return;
        };
        self.preview.loading = Some(path.clone());
        let absolute = root.join(&path);
        let read = cx
            .background_executor()
            .spawn(async move { read_preview(&absolute) });
        self.preview._task = Some(cx.spawn(async move |this, cx| {
            let result = read.await;
            this.update(cx, |this, cx| this.preview_loaded(path, result, cx))
                .ok();
        }));
    }

    pub(in crate::search::ui::project_search) fn preview_loaded(
        &mut self,
        path: PathBuf,
        result: Result<Document, SharedString>,
        cx: &mut Context<Self>,
    ) {
        // The selection has already moved to another file, so this read is no longer needed.
        if self.preview.loading.as_ref() != Some(&path) {
            return;
        }
        self.preview.loading = None;
        match result {
            Ok(document) => {
                let editor = cx.new(|cx| Editor::preview(document, cx));
                self.preview.message = None;
                self.preview.shown = Some((path, editor));
                self.sync_preview(cx);
            }
            Err(message) => self.preview.message = Some((path, message)),
        }
        cx.notify();
    }
}
