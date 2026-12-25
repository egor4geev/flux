use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Focusable, Window, div, px};

use crate::api::AgentConsoleEvent;
use crate::model::console::{NavOutcome, Section, TreeProjection, step_left, step_right};
use crate::ui::console::implementations::agent_console::ROW_PADDING;
use crate::ui::console::implementations::folders_ui::{
    group_box, group_line, group_name, quiet_line,
};
use crate::ui::console::{
    AgentConsole, CollapseOrParent, DraggedConsoleSession, ExpandOrChild, FocusFilter,
    aggregate_badges,
};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::tr;
use flux_base::theme::{Theme, UiColors};

impl AgentConsole {
    /// ⌘F: the search opens with what it had selected.
    pub(in crate::ui::console) fn focus_filter(
        &mut self,
        _: &FocusFilter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.store.read(cx).is_ready(cx) {
            return;
        }
        self.search_open = true;
        let focus = self.filter.focus_handle(cx);
        window.focus(&focus);
        self.filter.update(cx, |filter, cx| filter.select_all(cx));
        cx.notify();
    }

    /// Esc in the search, its button again: the whole list, the keyboard in it.
    pub(in crate::ui::console) fn close_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.search_open = false;
        self.filter.update(cx, |filter, cx| filter.set_text("", cx));
        self.scroll_to_selected.set(true);
        window.focus(&self.focus_handle);
        cx.notify();
    }

    fn render_now_header(
        &self,
        projection: &TreeProjection,
        ui: UiColors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let openness = self
            .disclosure
            .chevron(&Section::Now, self.now_open, window);
        let badges = (!self.now_open)
            .then(|| aggregate_badges(&projection.now_aggregate, "now", "all", ui))
            .flatten();
        div()
            .id("claude-console-now-header")
            .flex_none()
            .px(px(ROW_PADDING - 2.))
            .h(px(ui::metrics(cx).row))
            .rounded(px(RADIUS_SM))
            .flex()
            .items_center()
            .gap_1p5()
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.now_open = !this.now_open;
                this.disclosure.toggled(Section::Now, this.now_open);
                cx.notify();
            }))
            .child(flux_base::icons::chevron(openness, ui.text_muted).size(px(12.)))
            .child(group_name(tr("Now"), projection.now_count, ui))
            .children(badges)
            .into_any_element()
    }

    /// "Now": the active sessions in no folder and their history (the rows from `first` on). A
    /// session dragged onto it leaves its folder.
    pub(in crate::ui::console) fn render_now_section(
        &mut self,
        projection: &TreeProjection,
        first: usize,
        focused: bool,
        now: i64,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let mut section = group_box()
            .id("claude-console-now-section")
            .drag_over::<DraggedConsoleSession>(move |style, dragged, _, _| {
                if dragged.source_folder_id.is_some() {
                    style
                        .bg(ui.drop_target)
                        .border_color(UiColors::tint(ui.accent, 0.5))
                } else {
                    style
                }
            })
            .on_drop(cx.listener(|this, dragged: &DraggedConsoleSession, _, cx| {
                if dragged.source_folder_id.is_some() {
                    this.store.update(cx, |store, cx| {
                        store.move_session_to_folder(&dragged.target, None, cx);
                    });
                }
            }))
            .child(self.render_now_header(projection, ui, window, cx));
        for (index, row) in projection.rows.iter().enumerate().skip(first) {
            section =
                section.child(self.render_projected_row(index, row, focused, now, window, cx));
        }
        if self.now_open && projection.now_count == 0 && self.known_empty(cx) {
            section = section.child(
                quiet_line("claude-console-start", tr("Start a Chat"), ui).on_click(
                    cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(AgentConsoleEvent::NewSession)),
                ),
            );
        }
        div()
            .flex_none()
            .when(projection.has_any_folders && first > 0, |now| {
                now.child(group_line(ui))
            })
            .child(section)
            .into_any_element()
    }

    /// What looks empty is: the sessions are read and the search is quiet.
    pub(in crate::ui::console) fn known_empty(&self, cx: &gpui::App) -> bool {
        self.store.read(cx).saved_sessions().is_some() && !self.searching(cx)
    }

    /// Something is typed into the search.
    pub(in crate::ui::console) fn searching(&self, cx: &gpui::App) -> bool {
        self.search_open && !self.filter.read(cx).text().trim().is_empty()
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
                self.scroll_to_selected.set(true);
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
