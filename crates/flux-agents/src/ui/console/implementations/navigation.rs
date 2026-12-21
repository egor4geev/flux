use gpui::prelude::*;
use gpui::{AnyElement, Context, Focusable, Window, div, px};

use crate::model::console::{
    NavOutcome, ProjectedRow, Section, TreeProjection, step_left, step_right,
};
use crate::ui::console::implementations::agent_console::{
    ROW_INSET, ROW_PADDING, STATUS_GAP, STATUS_WIDTH,
};
use crate::ui::console::{AgentConsole, CollapseOrParent, ExpandOrChild, FocusFilter};
use flux_base::i18n::tr;
use flux_base::motion::unfold_style;
use flux_base::theme::{self, Theme};

impl AgentConsole {
    pub(in crate::ui::console) fn focus_filter(
        &mut self,
        _: &FocusFilter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.all_open {
            self.all_open = true;
            self.disclosure.toggled(Section::All, true);
        }
        self.scroll_to_all = true;
        let focus = self.filter.focus_handle(cx);
        window.focus(&focus);
        self.filter.update(cx, |filter, cx| filter.select_all(cx));
        cx.notify();
    }

    pub(in crate::ui::console) fn schedule_scroll_to_all(
        &mut self,
        all_child_index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !std::mem::take(&mut self.scroll_to_all) {
            return;
        }
        cx.on_next_frame(window, move |this, _, cx| {
            this.scroll.scroll_to_top_of_item(all_child_index);
            cx.notify();
        });
    }

    pub(in crate::ui::console) fn render_all_section(
        &mut self,
        projection: &TreeProjection,
        focused: bool,
        now: i64,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let rows = &projection.rows;
        let mut all_section = div().flex().flex_col().child(self.render_group_caption(
            Section::All,
            tr("All").into(),
            projection.all_count,
            window,
            cx,
        ));
        if self.all_open {
            let all: Vec<(usize, &ProjectedRow)> = rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row.key.section == Section::All)
                .collect();
            let unfold = all
                .first()
                .map_or(1., |(index, _)| self.disclosure.unfold(*index, window));
            all_section = all_section
                .child(unfold_style(
                    div()
                        .mx(px(ROW_INSET + 4.))
                        .mt_1()
                        .mb_1p5()
                        .child(self.filter.clone()),
                    unfold,
                ))
                .child(unfold_style(
                    div().child(self.render_show_archived(cx)),
                    unfold,
                ));
            if all.is_empty() {
                all_section = all_section.child(
                    div()
                        .px(px(ROW_INSET + ROW_PADDING + STATUS_WIDTH + STATUS_GAP))
                        .py_1()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(match projection.all_count {
                            None => tr("Reading the sessions…"),
                            Some(_) => tr("Nothing found"),
                        }),
                );
            }
            for (index, row) in all {
                all_section = all_section
                    .child(self.render_projected_row(index, row, focused, now, window, cx));
            }
        }
        all_section.into_any_element()
    }

    pub(in crate::ui::console) fn collapse_or_parent(
        &mut self,
        _: &CollapseOrParent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.folder_edit.is_some() || self.filter.focus_handle(cx).is_focused(window) {
            return;
        }
        let Some(selected) = self.selected.clone() else {
            return;
        };
        let rows = self.rows(cx);
        let outcome = step_left(rows.iter().map(|r| (&r.key, &r.kind)), &selected);
        self.apply_nav_outcome(outcome, cx);
    }

    pub(in crate::ui::console) fn expand_or_child(
        &mut self,
        _: &ExpandOrChild,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.folder_edit.is_some() || self.filter.focus_handle(cx).is_focused(window) {
            return;
        }
        let Some(selected) = self.selected.clone() else {
            return;
        };
        let rows = self.rows(cx);
        let outcome = step_right(rows.iter().map(|r| (&r.key, &r.kind)), &selected);
        self.apply_nav_outcome(outcome, cx);
    }

    fn apply_nav_outcome(&mut self, outcome: NavOutcome, cx: &mut Context<Self>) {
        match outcome {
            NavOutcome::None => {}
            NavOutcome::Select(key) => {
                self.selected = Some(key);
                cx.notify();
            }
            NavOutcome::SetFolderCollapsed {
                folder_id,
                collapsed,
            } => {
                self.store.update(cx, |store, cx| {
                    store.set_folder_collapsed(&folder_id, collapsed, cx)
                });
            }
            NavOutcome::SetFolderHistoryOpen { folder_id, open } => {
                if open {
                    self.folder_history_open.insert(folder_id);
                } else {
                    self.folder_history_open.remove(&folder_id);
                }
                cx.notify();
            }
            NavOutcome::SetSubagentsCollapsed {
                parent_key,
                collapsed,
            } => {
                if collapsed {
                    self.collapsed_parents.insert(parent_key);
                } else {
                    self.collapsed_parents.remove(&parent_key);
                }
                cx.notify();
            }
        }
    }
}
