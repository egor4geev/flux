use std::path::Path;

use flux_board::gallery::board_count_label;
use gpui::prelude::*;
use gpui::{AnyElement, Context, DismissEvent, SharedString, Window, div};

use crate::base::keymap;
use crate::base::picker::{Picker, PickerDelegate, ROW_HEIGHT, picker_heading};
use crate::base::theme::Theme;
use crate::i18n::{tr, trf};
use crate::search::model::file_finder::{FileQuery, FileRow, FileRows};
use crate::search::ui::file_finder::{FileFinder, PathRow, board_row, file_row, footer_text};

impl FileFinder {
    fn rows(&self) -> FileRows {
        let (boards, other_boards) = self.boards.counts();
        let mut rows = FileRows {
            boards,
            other_boards,
            ..FileRows::default()
        };
        if let Some(project) = &self.project {
            rows.files = project.matcher.match_count();
            if self.query.path.is_empty() {
                rows.recent = project.recent.len();
                if let Some(listing) = &project.listing {
                    rows.files = listing.len();
                }
            }
        }
        rows
    }
}

impl PickerDelegate for FileFinder {
    fn placeholder(&self) -> SharedString {
        match (self.boards.is_empty(), self.project.is_some()) {
            (true, _) => tr("Search files by name…"),
            (false, true) => tr("Search files and boards…"),
            (false, false) => tr("Search boards…"),
        }
        .into()
    }

    fn match_count(&self) -> usize {
        self.rows().count()
    }

    fn row_height(&self) -> f32 {
        if self.boards.get(0).is_some() {
            46.
        } else {
            ROW_HEIGHT
        }
    }

    fn selectable(&self, index: usize) -> bool {
        matches!(
            self.rows().at(index),
            Some(FileRow::Recent(_) | FileRow::File(_) | FileRow::Board(_))
        )
    }

    fn loading(&self) -> bool {
        self.project.as_ref().is_some_and(|p| p.walk.is_none())
    }

    fn update_matches(&mut self, query: &str, _: &mut Window, cx: &mut Context<Picker<Self>>) {
        self.query = FileQuery::parse(query);
        let root = self.project.as_ref().map(|p| p.root.as_path());
        self.boards.update(root, query, &self.query);
        if let Some(project) = &mut self.project {
            project.matcher.set_query(&self.query.path);
            project.matcher.tick();
        }
        cx.notify();
    }

    fn confirm(&mut self, index: usize, window: &mut Window, cx: &mut Context<Picker<Self>>) {
        let Some(row) = self.rows().at(index) else {
            return;
        };
        if let FileRow::Board(index) = row {
            if let Some((board, _)) = self.boards.get(index) {
                self.workspace
                    .update(cx, |workspace, cx| {
                        // Dismiss synchronously so a queued DismissEvent cannot close the viewer.
                        workspace.dismiss_modal(window, cx);
                        workspace.open_saved_board(&board.id, window, cx);
                    })
                    .ok();
            }
            return;
        }
        let Some(project) = &mut self.project else {
            return;
        };
        let Some(found) = project.found(row, self.query.path.is_empty()) else {
            return;
        };
        let path = flux_platform::join_slashed(&project.root, &found.path);
        let location = self.query.location(path.clone());
        cx.emit(DismissEvent);
        self.workspace
            .update(cx, |workspace, cx| match location {
                Some(location) => workspace.open_location(location, true, window, cx),
                None => workspace.open_files(vec![path], window, cx),
            })
            .ok();
    }

    fn render_match(
        &mut self,
        index: usize,
        _selected: bool,
        window: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(row) = self.rows().at(index) else {
            return div().into_any_element();
        };
        match row {
            FileRow::RecentHeading => return picker_heading(tr("Recent"), ui),
            FileRow::FilesHeading => return picker_heading(tr("Project files"), ui),
            FileRow::BoardsHeading => {
                let title = if self.query.path.is_empty() {
                    tr("Recent boards")
                } else {
                    tr("Boards")
                };
                return picker_heading(title, ui);
            }
            FileRow::OtherBoardsHeading => {
                return picker_heading(tr("Boards from other projects"), ui);
            }
            FileRow::Board(index) => {
                return match self.boards.get(index) {
                    Some((board, hit)) => board_row(board, hit, ui),
                    None => div().into_any_element(),
                };
            }
            _ => {}
        }
        let width = self.width().min(f32::from(window.viewport_size().width));
        let Some(project) = &mut self.project else {
            return div().into_any_element();
        };
        let Some(found) = project.found(row, self.query.path.is_empty()) else {
            return div().into_any_element();
        };
        let path = Path::new(&*found.path);
        let absolute = flux_platform::join_slashed(&project.root, &found.path);
        let status = project.git.read(cx).status_of(&absolute);
        let open = project.open.contains(path);
        let row = match found.positions.is_empty() {
            true => PathRow::plain(&found.path),
            false => PathRow::new(&found),
        };
        file_row(row, open, status, width, ui)
    }

    fn render_footer(&self, _: &mut Window, _: &mut Context<Picker<Self>>) -> Option<AnyElement> {
        let (near, other) = self.boards.counts();
        let mut parts = Vec::new();
        if near + other > 0 {
            parts.push(board_count_label(near + other));
        }
        if let Some(project) = &self.project {
            let total = project.matcher.item_count();
            let truncated = project.walk.is_some_and(|walk| walk.truncated);
            let matched = if self.query.path.is_empty() {
                total
            } else {
                project.matcher.match_count()
            };
            parts.push(footer_text(matched, total, truncated));
            if self.loading() {
                parts.push(tr("indexing…").to_string());
            }
        }
        (!parts.is_empty()).then(|| parts.join(" · ").into_any_element())
    }

    fn empty_message(&self) -> SharedString {
        match &self.project {
            None if self.boards.is_empty() => tr("No project folder"),
            _ if !self.boards.is_empty() && self.query.path.is_empty() => tr("No recent boards"),
            _ if !self.boards.is_empty() => tr("No matches"),
            Some(p) if p.matcher.item_count() == 0 => tr("No files in the project yet"),
            _ => tr("No matching files"),
        }
        .into()
    }

    fn empty_detail(&self) -> SharedString {
        if !self.boards.is_empty() && self.query.path.is_empty() {
            return tr("Type to search boards from other projects.").into();
        }
        match &self.project {
            None if self.boards.is_empty() => trf(
                "Open a folder with {0} to search across its files.",
                &[&keymap::shortcut("workspace::Open", "cmd-o")],
            )
            .into(),
            Some(p) if p.matcher.item_count() > 0 => {
                tr("Files that Git ignores are not listed here.").into()
            }
            _ => SharedString::default(),
        }
    }
}
