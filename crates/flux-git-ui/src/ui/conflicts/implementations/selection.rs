//! The selected files: the arrows, ⇧ and ⌘, the file that comes after one that is resolved.

use std::path::{Path, PathBuf};

use gpui::{ClickEvent, Context, Window};

use crate::ui::conflicts::ConflictsDialog;

impl ConflictsDialog {
    fn paths(&self) -> Vec<PathBuf> {
        self.files().map(|change| change.path.clone()).collect()
    }

    /// The files changed: what is left of the selection, or the first file.
    pub(in crate::ui::conflicts) fn keep_selection(&mut self) {
        let files = self.paths();
        self.selected.retain(|path| files.contains(path));
        let gone = |cursor: &PathBuf| !files.contains(cursor);
        if self.cursor.as_ref().is_none_or(gone) {
            self.cursor = self.selected.first().or(files.first()).cloned();
        }
        if self.selected.is_empty()
            && let Some(cursor) = &self.cursor
        {
            self.selected.push(cursor.clone());
            self.anchor = Some(cursor.clone());
        }
    }

    fn select_alone(&mut self, path: &Path) {
        self.selected = vec![path.to_path_buf()];
        self.anchor = Some(path.to_path_buf());
    }

    /// The files from where the range started to `at`.
    fn select_to(&mut self, files: &[PathBuf], at: usize) {
        let anchor = self.anchor.as_ref();
        let from = anchor.and_then(|anchor| files.iter().position(|file| file == anchor));
        let from = from.unwrap_or(at);
        self.selected = files[from.min(at)..=from.max(at)].to_vec();
    }

    pub(in crate::ui::conflicts) fn move_cursor(
        &mut self,
        step: isize,
        extend: bool,
        cx: &mut Context<Self>,
    ) {
        let files = self.paths();
        let cursor = self.cursor.as_ref();
        let current = cursor.and_then(|cursor| files.iter().position(|path| path == cursor));
        let next = match current {
            Some(at) => at.saturating_add_signed(step).min(files.len() - 1),
            None if files.is_empty() => return,
            None => 0,
        };
        match extend {
            true => self.select_to(&files, next),
            false => self.select_alone(&files[next]),
        }
        self.cursor = Some(files[next].clone());
        cx.notify();
    }

    /// A click on a file: alone; ⌘ — added or taken away; ⇧ — the range from the last click; twice — the merge tool.
    pub(in crate::ui::conflicts) fn click(
        &mut self,
        path: &Path,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let modifiers = event.modifiers();
        self.cursor = Some(path.to_path_buf());
        if event.click_count() == 2 {
            self.select_alone(path);
            return self.merge(window, cx);
        }
        if modifiers.secondary() {
            match self.selected.iter().position(|selected| selected == path) {
                Some(at) => drop(self.selected.remove(at)),
                None => self.selected.push(path.to_path_buf()),
            }
            self.anchor = Some(path.to_path_buf());
        } else if modifiers.shift {
            let files = self.paths();
            let at = files.iter().position(|file| file == path).unwrap_or(0);
            self.select_to(&files, at);
        } else {
            self.select_alone(path);
        }
        cx.notify();
    }
}
