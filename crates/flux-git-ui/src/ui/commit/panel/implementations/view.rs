//! The panel as a whole: the tab shown, its actions, the edge that is dragged.

use crate::actions::UseMessage;
use crate::api::CommitPanelEvent;
use crate::ui::commit::panel::OpenChangesWindow;
use crate::ui::commit::panel::{
    AcceptTheirs, AcceptYours, Cancel, CollapseAll, CommitAndPush, CommitChanges, CommitPanel,
    CommitTab, ExpandAll, FocusMessage, GenerateCommitMessage, Refresh, SelectFirst, SelectLast,
    SelectNext, SelectPrevious, ShowCommitTab, ShowStashTab, ToggleAmend, ToggleGroupByDirectory,
};
use flux_base::components::{self as ui};
use flux_base::context_menu::ContextMenu;
use flux_base::motion::{self};
use flux_base::theme::{self, Theme};
use flux_editor::{self as editor};
use flux_git::ConflictSide;
use gpui::Focusable;
use gpui::prelude::*;
use gpui::{
    Context, Div, DragMoveEvent, MouseButton, MouseDownEvent, Render, Window, div, px, uniform_list,
};
use std::ops::Range;

impl Render for CommitPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.read_unread_chats(cx);
        let ui = Theme::ui(cx);
        self.resizing &= cx.has_active_drag();
        let root =
            div()
                .key_context("CommitPanel")
                .relative()
                .h_full()
                .map(|root| match self.in_window {
                    true => root.w_full(),
                    false => root.flex_none().w(px(self.width.get())),
                })
                .flex()
                .flex_col()
                .font_family(theme::ui_font())
                .text_size(px(theme::TEXT_MD))
                .text_color(ui.foreground)
                .on_action(cx.listener(|this, _: &CommitChanges, window, cx| {
                    this.commit_checked(false, window, cx)
                }))
                .on_action(cx.listener(|this, _: &CommitAndPush, window, cx| {
                    this.commit_checked(true, window, cx)
                }))
                .on_action(cx.listener(|this, _: &ToggleAmend, _, cx| this.toggle_amend(cx)))
                .on_action(
                    cx.listener(|this, _: &GenerateCommitMessage, _, cx| this.generate_message(cx)),
                )
                .on_action(cx.listener(|this, action: &UseMessage, _, cx| {
                    if let Some(message) = this.history.get(action.0).cloned() {
                        this.set_message(&message, cx);
                    }
                }))
                .on_action(cx.listener(|this, _: &ShowCommitTab, window, cx| {
                    this.switch_tab(CommitTab::Commit, window, cx);
                    this.focus_changes(window, cx);
                }))
                .on_action(cx.listener(|_, _: &OpenChangesWindow, _, cx| {
                    cx.emit(CommitPanelEvent::OpenWindow)
                }))
                .on_action(
                    cx.listener(|this, _: &ShowStashTab, window, cx| this.show_stash(window, cx)),
                )
                // Esc in the message field, with nothing for the field to clear: back to the editor.
                .on_action(cx.listener(|_, _: &editor::Cancel, _, cx| {
                    cx.emit(CommitPanelEvent::FocusEditor)
                }))
                .on_drag_move(cx.listener(
                    |this, event: &DragMoveEvent<ui::DraggedLeftIslandEdge>, _, cx| {
                        let width = f32::from(event.event.position.x - event.bounds.left())
                            - ui::resize_handle_center(ui::style(cx));
                        this.width.set(width);
                        this.resizing = true;
                        cx.notify();
                    },
                ))
                .child(self.render_tabs(cx))
                .child(self.render_toolbar(window, cx));
        // The tab's content fades in when the tab is switched.
        if self
            .tab_switched
            .is_some_and(|since| !motion::running(since, motion::FADE))
        {
            self.tab_switched = None;
        }
        let shown = self
            .tab_switched
            .map_or(1., |since| motion::animate(since, motion::FADE, window));
        let content = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .when(shown < 1., |content| content.opacity(shown));
        let content = match self.tab {
            CommitTab::Commit => self.render_commit_tab(content, window, cx),
            CommitTab::Stash => content.child(div().flex_1().min_h_0().child(self.stash.clone())),
        };
        let center = ui::resize_handle_center(ui::style(cx));
        root.child(content)
            .when(!self.in_window, |root| {
                root.child(ui::left_island_resize_handle(
                    "commit-resize",
                    self.resizing,
                    center,
                    ui,
                ))
            })
            .child(ContextMenu::slot(
                "commit-menu",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ))
    }
}

impl CommitPanel {
    /// The Commit tab: the banners of operations in progress, the changes, the message, Commit.
    fn render_commit_tab(&mut self, root: Div, window: &mut Window, cx: &mut Context<Self>) -> Div {
        // Arrivals that have unfolded are forgotten.
        self.arrivals
            .retain(|_, since| motion::running(*since, motion::SMOOTH));
        let focused = self.focus_handle.contains_focused(window, cx)
            || self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.menu.focus_handle(cx).is_focused(window));
        let list = if self.rows.is_empty() {
            self.render_empty(cx)
        } else {
            uniform_list(
                "commit-rows",
                self.rows.len(),
                cx.processor(move |this, range: Range<usize>, window, cx| {
                    range
                        .map(|index| this.render_row(index, focused, window, cx))
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(self.scroll.clone())
            .size_full()
            .into_any_element()
        };
        let banners = self.render_banners(cx);
        root.children(banners)
            .child(
                list_actions(div().key_context("CommitChanges"), cx)
                    .track_focus(&self.focus_handle)
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id("commit-list")
                            .flex_1()
                            .min_h_0()
                            .pt_0p5()
                            .pb_2()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, _| window.focus(&this.focus_handle)),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                                    this.secondary_click(None, event.position, window, cx)
                                }),
                            )
                            .child(list),
                    ),
            )
            .child(self.render_compose(window, cx))
    }
}

/// The keys of the list of changes.
fn list_actions(list: Div, cx: &mut Context<CommitPanel>) -> Div {
    list.on_action(cx.listener(|this, _: &SelectNext, _, cx| {
        this.move_selection(|current, _| current.map_or(0, |i| i + 1), cx)
    }))
    .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| {
        this.move_selection(|current, _| current.map_or(0, |i| i.saturating_sub(1)), cx)
    }))
    .on_action(cx.listener(|this, _: &SelectFirst, _, cx| this.move_selection(|_, _| 0, cx)))
    .on_action(cx.listener(|this, _: &SelectLast, _, cx| this.move_selection(|_, len| len - 1, cx)))
    .on_action(cx.listener(CommitPanel::expand))
    .on_action(cx.listener(CommitPanel::collapse))
    .on_action(cx.listener(CommitPanel::toggle_checked))
    .on_action(cx.listener(CommitPanel::show_diff))
    .on_action(cx.listener(CommitPanel::jump_to_source))
    .on_action(cx.listener(CommitPanel::rollback))
    .on_action(cx.listener(CommitPanel::show_diff_with_head))
    .on_action(cx.listener(CommitPanel::move_to_changes))
    .on_action(cx.listener(CommitPanel::delete))
    .on_action(cx.listener(CommitPanel::copy_path))
    .on_action(cx.listener(CommitPanel::add_to_gitignore))
    .on_action(cx.listener(CommitPanel::merge_file))
    .on_action(cx.listener(|this, _: &AcceptYours, _, cx| this.accept(ConflictSide::Ours, cx)))
    .on_action(cx.listener(|this, _: &AcceptTheirs, _, cx| this.accept(ConflictSide::Theirs, cx)))
    .on_action(cx.listener(CommitPanel::stash_selected))
    .on_action(cx.listener(|this, _: &ExpandAll, _, cx| this.set_all_expanded(true, cx)))
    .on_action(cx.listener(|this, _: &CollapseAll, _, cx| this.set_all_expanded(false, cx)))
    .on_action(cx.listener(|this, _: &ToggleGroupByDirectory, _, cx| {
        this.group_by_directory = !this.group_by_directory;
        this.rebuild(cx);
    }))
    .on_action(
        cx.listener(|this, _: &Refresh, _, cx| this.git.update(cx, |git, cx| git.refresh(cx))),
    )
    .on_action(cx.listener(CommitPanel::show_context_menu))
    .on_action(cx.listener(|this, _: &FocusMessage, window, cx| this.focus_message(window, cx)))
    .on_action(cx.listener(|_, _: &Cancel, _, cx| cx.emit(CommitPanelEvent::FocusEditor)))
}
