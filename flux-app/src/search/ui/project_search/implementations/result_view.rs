use std::ops::Range;

use gpui::prelude::*;
use gpui::{AnyElement, Context, div, px, uniform_list};

use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::keymap;
use crate::base::theme::Theme;
use crate::i18n::{tr, trf};
use crate::search::model::project_search::Status;
use crate::search::ui::project_search::ProjectSearch;

/// The rows while the first results are on their way, by their widths.
const SKELETON_WIDTHS: [f32; 5] = [240., 420., 340., 200., 380.];

impl ProjectSearch {
    /// The results list or, if there is nothing to show, a large explanation in the center.
    pub(in crate::search::ui::project_search) fn render_results(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        if self.rows.is_empty() && self.status == Status::Searching {
            return div()
                .px_4()
                .pt_2()
                .flex()
                .flex_col()
                .gap(px(16.))
                .children(SKELETON_WIDTHS.map(|width| ui::skeleton(width, ui)))
                .into_any_element();
        }
        if let Some((name, title, detail)) = self.empty_state() {
            return ui::empty_state(name, title, detail, ui)
                .size_full()
                .into_any_element();
        }
        uniform_list(
            "project-search-results",
            self.rows.len(),
            cx.processor(|this, range: Range<usize>, window, cx| {
                range
                    .map(|index| this.render_row(index, window, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(self.scroll.clone())
        .size_full()
        .into_any_element()
    }

    /// Icon, title and explanation of the empty list; `None` means show the list.
    fn empty_state(&self) -> Option<(IconName, String, String)> {
        if !self.rows.is_empty() {
            return None;
        }
        Some(match &self.status {
            Status::NoRoot => (
                IconName::Folder,
                tr("No project folder").into(),
                trf(
                    "Open a folder with {0} to search across its files.",
                    &[&keymap::shortcut("workspace::Open", "cmd-o")],
                ),
            ),
            Status::Idle => (
                IconName::FindInFiles,
                tr("Search across the project").into(),
                tr("Type text to find it in every file, or a file’s name to open the file.").into(),
            ),
            Status::Searching => return None,
            Status::Done(_) => (
                IconName::Search,
                trf("No results for “{0}”", &[&self.last_query]),
                self.narrowed_hint(),
            ),
            Status::Error(message) => (
                IconName::Error,
                tr("Invalid regular expression").into(),
                message.clone(),
            ),
            Status::BadMask(message) => (
                IconName::Error,
                tr("Invalid file mask").into(),
                message.clone(),
            ),
        })
    }

    /// What to try when nothing is found: only what may be in the way.
    fn narrowed_hint(&self) -> String {
        let switches = self.case_sensitive || self.whole_word || self.regex;
        match (switches, self.masked) {
            (false, false) => tr("Check the spelling."),
            (true, false) => tr("Check the spelling or turn off Match Case, Words and Regex."),
            (false, true) => tr("Check the spelling or clear the file mask."),
            (true, true) => tr(
                "Check the spelling, turn off Match Case, Words and Regex, or clear the file mask.",
            ),
        }
        .into()
    }
}
