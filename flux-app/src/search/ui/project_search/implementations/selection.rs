use gpui::{Context, Focusable, ScrollStrategy, Window};

use crate::search::api::ProjectSearchEvent;
use crate::search::model::project_search::{
    Row, fallback_row, location_for, picked, row_of_pick, step_rows,
};
use crate::search::ui::project_search::ProjectSearch;

impl ProjectSearch {
    pub(in crate::search::ui::project_search) fn selected_row(&self) -> Option<Row> {
        self.rows.get(self.selected?).copied()
    }

    /// Selects the row `steps` steps forward or backward — a file found by name, «N more files» or
    /// a match (at the edge of the list, the outermost one).
    pub(in crate::search::ui::project_search) fn select_match(
        &mut self,
        forward: bool,
        steps: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = step_rows(&self.rows, self.selected, forward, steps) else {
            return;
        };
        self.select_row(row, cx);
        // Scrolls by the minimum amount: down, the row ends up at the bottom edge; up, at the top
        // edge, together with the file header or the heading if the row is the first under it.
        if forward {
            self.scroll.scroll_to_item(row, ScrollStrategy::Bottom);
        } else {
            let top = match row.checked_sub(1).map(|above| self.rows[above]) {
                Some(Row::File(_) | Row::Heading(_)) => row - 1,
                _ => row,
            };
            self.scroll.scroll_to_item(top, ScrollStrategy::Top);
        }
    }

    /// The user selected a row (arrows, click): the selection is pinned and the preview follows it.
    pub(in crate::search::ui::project_search) fn select_row(
        &mut self,
        row: usize,
        cx: &mut Context<Self>,
    ) {
        self.selected = Some(row);
        self.selection_pinned = true;
        self.show_preview(true, cx);
        cx.notify();
    }

    /// A click on a file header: collapses or expands its rows. A selection in a collapsed file
    /// moves to the nearest visible match.
    pub(in crate::search::ui::project_search) fn toggle_file(
        &mut self,
        file: usize,
        cx: &mut Context<Self>,
    ) {
        let picked = picked(&self.rows, self.selected, &self.results, &self.named.hits);
        let path = self.results[file].path.clone();
        let open = self.collapsed.remove(&path);
        if !open {
            self.collapsed.insert(path.clone());
        }
        self.disclosure.toggled(path, open);
        self.set_rows();
        self.selected = picked.and_then(|pick| {
            row_of_pick(&self.rows, &self.results, &self.named.hits, &pick)
                .or_else(|| fallback_row(&self.rows, file))
        });
        self.sync_preview(cx);
        cx.notify();
    }

    /// Opens the selected match or file in the editor and closes the window; «N more files» shows
    /// the rest of the files.
    pub(in crate::search::ui::project_search) fn open_selected(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        match self.selected_row() {
            Some(Row::Line { file, line }) => {
                let location = location_for(&root, &self.results[file], line);
                self.previous_focus = None;
                cx.emit(ProjectSearchEvent::Open {
                    location,
                    focus: true,
                });
                self.close(cx);
            }
            Some(Row::NamedFile(hit)) => {
                let path = flux_platform::join_slashed(&root, &self.named.hits[hit].path);
                self.previous_focus = None;
                cx.emit(ProjectSearchEvent::OpenFile(path));
                self.close(cx);
            }
            Some(Row::MoreFiles) => self.expand_named(cx),
            _ => {}
        }
    }

    /// A click on a toggle or its shortcut: searches again and moves focus to the field.
    pub(in crate::search::ui::project_search) fn toggle_option(
        &mut self,
        option: fn(&mut Self) -> &mut bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = option(self);
        *value = !*value;
        self.schedule_search(cx);
        window.focus(&self.query.focus_handle(cx));
        cx.notify();
    }
}
