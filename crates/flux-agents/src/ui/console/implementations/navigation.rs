use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Focusable, Window, div, px};

use crate::api::AgentConsoleEvent;
use crate::model::console::{
    NavOutcome, ProjectedRow, Section, TreeProjection, step_left, step_right,
};
use crate::ui::console::implementations::agent_console::{
    ROW_INSET, ROW_PADDING, SESSION_GAP, STATUS_GAP, STATUS_WIDTH,
};
use crate::ui::console::{
    AgentConsole, CollapseOrParent, DraggedConsoleSession, ExpandOrChild, FocusFilter,
    aggregate_badges,
};
use flux_base::components::{self as ui, RADIUS_MD, RADIUS_SM};
use flux_base::i18n::tr;
use flux_base::motion::unfold_style;
use flux_base::theme::{self, Theme, UiColors};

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
        let count = projection.total_active_count;
        let badges = (!self.now_open)
            .then(|| aggregate_badges(&projection.now_aggregate, "now", "all", ui))
            .flatten();
        div()
            .id("claude-console-now-header")
            .flex_none()
            .mx(px(ROW_INSET - 5.))
            .px(px(ROW_PADDING - 2.))
            .h(px(28.))
            .rounded(px(RADIUS_SM))
            .flex()
            .items_center()
            .gap_1()
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.dim)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.now_open = !this.now_open;
                this.disclosure.toggled(Section::Now, this.now_open);
                cx.notify();
            }))
            .child(flux_base::icons::chevron(openness, ui.dim).size(px(12.)))
            .child(tr("Now"))
            .when(count > 0, |c| {
                c.child(div().text_color(ui.text_disabled).child(count.to_string()))
            })
            .children(badges)
            .into_any_element()
    }

    /// Always-visible collapsible "Now" section listing all active sessions (both unfoldered and
    /// foldered) and acting as a drop target to remove a session dragged out of a folder.
    pub(in crate::ui::console) fn render_now_section(
        &mut self,
        projection: &TreeProjection,
        focused: bool,
        now: i64,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let count = projection.total_active_count;
        let mut section = div()
            .id("claude-console-now-section")
            .mt(px(if projection.has_any_folders { 8. } else { 4. }))
            .mx(px(4.))
            .py(px(1.))
            .rounded(px(RADIUS_MD))
            .border_1()
            .border_color(gpui::transparent_black())
            .flex()
            .flex_col()
            .drag_over::<DraggedConsoleSession>(move |style, dragged, _, _| {
                if dragged.source_folder_id.is_some() && dragged.source_section != Section::Now {
                    style
                        .bg(ui.drop_target)
                        .border_color(UiColors::tint(ui.accent, 0.5))
                } else {
                    style
                }
            })
            .on_drop(cx.listener(|this, dragged: &DraggedConsoleSession, _, cx| {
                if dragged.source_folder_id.is_some() && dragged.source_section != Section::Now {
                    this.store.update(cx, |store, cx| {
                        store.move_session_to_folder(&dragged.target, None, cx);
                    });
                }
            }))
            .child(self.render_now_header(projection, ui, window, cx));
        if self.now_open {
            if count == 0 {
                section = section.child(
                    div()
                        .mx(px(ROW_INSET - 5.))
                        .px(px(ROW_PADDING))
                        .py(px(6.))
                        .flex()
                        .items_center()
                        .gap_3()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(div().flex_1().child(tr("No sessions")))
                        .child(
                            ui::text_button("claude-console-start", tr("New Session"), false, ui)
                                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                                    cx.emit(AgentConsoleEvent::NewSession)
                                })),
                        ),
                );
            } else {
                let mut sessions = div().flex().flex_col().gap(px(SESSION_GAP));
                for (index, row) in projection.rows.iter().enumerate() {
                    if row.key.section == Section::Now {
                        sessions = sessions
                            .child(self.render_projected_row(index, row, focused, now, window, cx));
                    }
                }
                section = section.child(sessions);
            }
        }
        section.into_any_element()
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
