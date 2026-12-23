use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use flux_search::{FileMask, FileMatches, GrepSummary, QueryError};
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::{Context, ScrollStrategy};

use crate::search::model::project_search::{
    Pick, Row, Status, add_files, layout, next_selectable_row, picked, row_of_pick, rows_of_file,
    search_query,
};
use crate::search::services::project_search::run_search;
use crate::search::ui::project_search::{Preview, ProjectSearch};

/// Pause after the query changes: a word typed in one go triggers a single search.
const SEARCH_DELAY: Duration = Duration::from_millis(150);

impl ProjectSearch {
    /// The query or a toggle changed: the previous search is canceled immediately, and the new one
    /// starts after a pause.
    pub(in crate::search::ui::project_search) fn schedule_search(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.cancel_search();
        let query = search_query(
            self.query.read(cx).text(),
            self.case_sensitive,
            self.whole_word,
            self.regex,
        );
        self.named.expanded = false;
        let Some(root) = self.root.clone() else {
            return self.nothing_to_search(Status::NoRoot, cx);
        };
        if query.is_empty() {
            return self.nothing_to_search(Status::Idle, cx);
        }
        let files = match self.file_mask(cx) {
            Ok(files) => files,
            Err(error) => return self.nothing_to_search(Status::BadMask(error.message), cx),
        };
        let cancel = self.cancel.clone();
        self.search = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SEARCH_DELAY).await;
            let started = this.update(cx, |this, cx| {
                if this.refresh.is_some() {
                    return this.match_names(cx);
                }
                this.clear_results();
                this.status = Status::Searching;
                // The files by name are matched alongside; until they come, those of the
                // previous query stay (no flicker while typing).
                this.match_names(cx);
                cx.notify();
            });
            if started.is_err() {
                return;
            }
            let (sender, mut receiver) = mpsc::unbounded();
            let search = cx
                .background_executor()
                .spawn(async move { run_search(root, query, files, cancel, sender) });
            // The channel closes when the search finishes (the sender is dropped).
            while let Some(file) = receiver.next().await {
                let mut batch = vec![file];
                while let Ok(file) = receiver.try_recv() {
                    batch.push(file);
                }
                let added = this.update(cx, |this, cx| {
                    this.add_files(batch, cx);
                    cx.notify();
                });
                if added.is_err() {
                    return;
                }
            }
            let summary = search.await;
            this.update(cx, |this, cx| {
                this.finish(summary, cx);
                cx.notify();
            })
            .ok();
        }));
    }

    pub(in crate::search::ui::project_search) fn cancel_search(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Arc::new(AtomicBool::new(false));
        self.search = None;
        self.refresh = None;
    }

    /// The window is open again with the query it had: the files may have changed since. The
    /// results stay, with what is collapsed and selected, until the new ones are all here.
    pub(in crate::search::ui::project_search) fn repeat_search(&mut self, cx: &mut Context<Self>) {
        match self.status {
            // Hidden before it ended, the search went on.
            Status::Searching => {}
            Status::Done(_) => {
                self.schedule_search(cx);
                self.refresh = Some(Default::default());
            }
            _ => self.schedule_search(cx),
        }
    }

    /// Only these files are searched; `None` — all of them.
    pub(in crate::search::ui::project_search) fn file_mask(
        &self,
        cx: &Context<Self>,
    ) -> Result<Option<FileMask>, QueryError> {
        FileMask::parse(&self.mask.read(cx).text())
    }

    /// There is nothing to look for, or it can't be looked for: `status` says why.
    fn nothing_to_search(&mut self, status: Status, cx: &mut Context<Self>) {
        self.named.clear();
        self.clear_results();
        self.preview = Preview::default();
        self.status = status;
        cx.notify();
    }

    /// Clears the text results (the files by name are replaced when they are matched again). The
    /// preview stays until new results arrive, so it does not flicker while the search is running.
    pub(in crate::search::ui::project_search) fn clear_results(&mut self) {
        self.results.clear();
        self.collapsed.clear();
        self.found = (0, 0);
        self.rows = self.layout();
        self.selected = next_selectable_row(&self.rows, None, true);
        self.selection_pinned = false;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
    }

    /// A batch of files from the search: they are inserted in path order; the selection stays on
    /// the same row (if the user made it) or moves to the first one.
    pub(in crate::search::ui::project_search) fn add_files(
        &mut self,
        files: Vec<FileMatches>,
        cx: &mut Context<Self>,
    ) {
        if let Some((results, found)) = &mut self.refresh {
            return add_files(results, found, files);
        }
        let pinned = self.pinned();
        add_files(&mut self.results, &mut self.found, files);
        self.relayout(pinned, cx);
    }

    /// The rows for the current results and files by name.
    pub(in crate::search::ui::project_search) fn layout(&self) -> Vec<Row> {
        layout(
            self.named.shown(),
            self.named.more() > 0,
            &self.results,
            &self.collapsed,
        )
    }

    /// The rows laid out again; a file the user just expanded unfolds its rows.
    pub(in crate::search::ui::project_search) fn set_rows(&mut self) {
        self.rows = self.layout();
        let (rows, results) = (&self.rows, &self.results);
        self.disclosure
            .rows_changed(|path| rows_of_file(rows, results, path));
    }

    /// The row the user picked (arrows, click), to keep the selection on it when the rows change.
    pub(in crate::search::ui::project_search) fn pinned(&self) -> Option<Pick> {
        picked(&self.rows, self.selected, &self.results, &self.named.hits)
            .filter(|_| self.selection_pinned)
    }

    /// The rows changed: the selection stays on the row the user picked, otherwise (or when it is
    /// gone) goes to the first row that can be picked — a file found by name, if there is one.
    pub(in crate::search::ui::project_search) fn relayout(
        &mut self,
        pinned: Option<Pick>,
        cx: &mut Context<Self>,
    ) {
        self.set_rows();
        self.selected = match pinned
            .and_then(|pick| row_of_pick(&self.rows, &self.results, &self.named.hits, &pick))
        {
            Some(row) => Some(row),
            None => {
                self.selection_pinned = false;
                next_selectable_row(&self.rows, None, true)
            }
        };
        self.sync_preview(cx);
    }

    pub(in crate::search::ui::project_search) fn finish(
        &mut self,
        summary: Result<GrepSummary, QueryError>,
        cx: &mut Context<Self>,
    ) {
        if let Some((results, found)) = self.refresh.take() {
            // The selection stays on its result even if it was made by the search itself.
            let selected = picked(&self.rows, self.selected, &self.results, &self.named.hits);
            self.results = results;
            self.found = found;
            self.relayout(selected, cx);
        }
        self.status = match summary {
            Ok(summary) => Status::Done(summary),
            Err(error) => Status::Error(error.message),
        };
        self.sync_preview(cx);
    }
}
