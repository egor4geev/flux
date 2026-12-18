use std::collections::HashSet;

use flux_search::match_list;
use gpui::prelude::*;
use gpui::{AnyElement, Context, DismissEvent, SharedString, WeakEntity, Window, div, px};

use crate::base::icons::file_icon;
use crate::base::picker::{Picker, PickerDelegate, highlighted_text};
use crate::base::theme::{self, Theme};
use crate::editor::model::locations::{ListKind, LocationList, LocationRow};
use crate::editor::navigation::{self, Place};
use crate::i18n::{tr, trf, trn};
use crate::workspace::Workspace;

impl LocationList {
    pub(in crate::editor::model::locations) fn new(
        kind: ListKind,
        rows: Vec<LocationRow>,
        workspace: WeakEntity<Workspace>,
        origin: Option<Place>,
    ) -> Self {
        let labels = rows
            .iter()
            .map(|row| format!("{} {}", row.text, row.place))
            .collect();
        let files = rows
            .iter()
            .map(|row| &row.target.path)
            .collect::<HashSet<_>>()
            .len();
        Self {
            kind,
            rows,
            labels,
            matches: Vec::new(),
            filtering: false,
            files,
            workspace,
            origin,
        }
    }
}

impl PickerDelegate for LocationList {
    fn placeholder(&self) -> SharedString {
        match &self.kind {
            ListKind::Definitions => tr("Filter definitions…").into(),
            ListKind::Usages {
                symbol: Some(symbol),
            } => trf("Filter usages of {0}…", &[symbol]).into(),
            ListKind::Usages { symbol: None } => tr("Filter usages…").into(),
        }
    }

    fn match_count(&self) -> usize {
        self.matches.len()
    }

    fn update_matches(&mut self, query: &str, _: &mut Window, cx: &mut Context<Picker<Self>>) {
        self.matches = match_list(query, &self.labels);
        self.filtering = !query.trim().is_empty();
        cx.notify();
    }

    fn confirm(&mut self, index: usize, window: &mut Window, cx: &mut Context<Picker<Self>>) {
        let Some(row) = self.matches.get(index).map(|found| &self.rows[found.index]) else {
            return;
        };
        let (target, origin) = (row.target.clone(), self.origin.clone());
        cx.emit(DismissEvent);
        self.workspace
            .update(cx, |workspace, cx| {
                navigation::jump(workspace, target, origin, window, cx)
            })
            .ok();
    }

    fn render_match(
        &mut self,
        index: usize,
        _selected: bool,
        _: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(found) = self.matches.get(index) else {
            return div().into_any_element();
        };
        let row = &self.rows[found.index];
        // Matched characters of the label: the code first, then (after a space) the place.
        let text_len = row.text.chars().count();
        let (text_positions, place_positions) = if self.filtering {
            let (text, place): (Vec<usize>, Vec<usize>) =
                found.positions.iter().partition(|&&p| p < text_len);
            let place = place
                .into_iter()
                .filter_map(|p| p.checked_sub(text_len + 1))
                .collect();
            (text, place)
        } else {
            (row.symbol.clone().collect(), Vec::new())
        };
        let file = file_icon(&row.file_name, &ui);
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_2p5()
            .whitespace_nowrap()
            .child(file.render())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .font_family(theme::code_font())
                    .text_color(ui.foreground)
                    .child(highlighted_text(
                        row.text.clone(),
                        &text_positions,
                        ui.match_text,
                    )),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(highlighted_text(
                        row.place.clone(),
                        &place_positions,
                        ui.match_text,
                    )),
            )
            .into_any_element()
    }

    fn render_footer(&self, _: &mut Window, _: &mut Context<Picker<Self>>) -> Option<AnyElement> {
        let count = self.rows.len();
        let text = match self.kind {
            ListKind::Definitions => trn(count, "{n} definition", "{n} definitions"),
            ListKind::Usages { .. } => format!(
                "{} {}",
                trn(count, "{n} usage", "{n} usages"),
                trn(self.files, "in {n} file", "in {n} files")
            ),
        };
        Some(text.into_any_element())
    }

    fn empty_message(&self) -> SharedString {
        tr("No matching places").into()
    }

    fn confirm_label(&self) -> &'static str {
        tr("go")
    }
}
