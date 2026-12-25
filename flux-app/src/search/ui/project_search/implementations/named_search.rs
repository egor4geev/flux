use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use flux_search::is_name_query;
use gpui::Context;

use crate::search::model::project_search::row_of_named;
use crate::search::services::project_search::{match_names, project_paths};
use crate::search::ui::project_search::ProjectSearch;

impl ProjectSearch {
    /// Walks the project's files in the background (the window opens, the root changes); when the
    /// walk ends, the query is matched against them again.
    pub(in crate::search::ui::project_search) fn walk_files(&mut self, cx: &mut Context<Self>) {
        self.named.cancel.store(true, Ordering::Relaxed);
        self.named.cancel = Arc::new(AtomicBool::new(false));
        let Some(root) = self.root.clone() else {
            self.named._walk = None;
            return;
        };
        let cancel = self.named.cancel.clone();
        let walk = cx
            .background_executor()
            .spawn(async move { project_paths(root, cancel) });
        self.named._walk = Some(cx.spawn(async move |this, cx| {
            let paths = walk.await;
            this.update(cx, |this, cx| {
                this.named.paths = Some(Arc::new(paths));
                this.match_names(cx);
            })
            .ok();
        }));
    }

    /// Matches the query against the files' names in the background; a query that can't be a name
    /// (spaces, the characters of code) and a regular expression find no files.
    pub(in crate::search::ui::project_search) fn match_names(&mut self, cx: &mut Context<Self>) {
        let query = self.query.read(cx).text();
        if self.regex || !is_name_query(&query) {
            if !self.named.hits.is_empty() {
                let pinned = self.pinned();
                self.named.clear();
                self.relayout(pinned, cx);
                cx.notify();
            }
            self.named._matching = None;
            return;
        }
        let Some(paths) = self.named.paths.clone() else {
            // The walk is running: it matches when it ends.
            return;
        };
        // A broken mask is an error of the whole search; here it finds nothing new.
        let Ok(files) = self.file_mask(cx) else {
            return;
        };
        let matching = cx
            .background_executor()
            .spawn(async move { match_names(query, files, paths) });
        self.named._matching = Some(cx.spawn(async move |this, cx| {
            let (hits, total) = matching.await;
            this.update(cx, |this, cx| {
                let pinned = this.pinned();
                this.named.hits = hits;
                this.named.total = total;
                this.relayout(pinned, cx);
                cx.notify();
            })
            .ok();
        }));
    }

    /// «N more files»: all the files found by name; the selection goes to the first one that was
    /// hidden.
    pub(in crate::search::ui::project_search) fn expand_named(&mut self, cx: &mut Context<Self>) {
        let first_hidden = self.named.shown();
        self.named.expanded = true;
        self.set_rows();
        if let Some(row) = row_of_named(&self.rows, first_hidden) {
            self.selected = Some(row);
            self.selection_pinned = true;
        }
        self.sync_preview(cx);
        cx.notify();
    }
}
