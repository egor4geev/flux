//! The drawing of the interactive rebase: the plan on the left, the oldest commit first, and the message of the chosen
//! commit on the right.

use flux_git::RebaseAction;
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, DismissEvent, DragMoveEvent, Entity, Focusable, FontWeight,
    Pixels, Point, Render, Stateful, Window, div, px,
};

use crate::model::rebase::{melds, problem, short};
use crate::ui::rebase::{
    ActionMenu, Dismiss, DraggedRow, Drop, Edit, ExtendNext, ExtendPrevious, Fixup, FocusMessage,
    MoveDown, MoveUp, Pick, RebaseDialog, Reword, SelectNext, SelectPrevious, Squash, Start,
    action_look,
};
use crate::ui::rows::{self, RowLook};
use flux_base::components::{self as ui, RADIUS_MD, RADIUS_SM};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::{tr, trf, trn};
use flux_base::icons::{IconName, icon};
use flux_base::sheet::{self, Sheet, SheetButton};
use flux_base::theme::{self, Theme};

const HEIGHT: f32 = 330.;

/// What the dialog has besides them: its title, margins and buttons.
const AROUND: f32 = 165.;

const MESSAGE: f32 = 330.;

/// Taller than the rows of the other lists: there is a control in it.
const ROW: f32 = 32.;

const ACTION_WIDTH: f32 = 146.;

/// A squashed commit stands under the one it goes into.
const MELD: f32 = 16.;

impl RebaseDialog {
    /// The menu of a commit's action, for everything selected.
    fn open_actions(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.selected.contains(&index) {
            self.select(index, false, cx);
        }
        // The items go to the list.
        window.focus(&self.list_focus);
        let now = self.rows.get(index).map(|row| row.action);
        let menu = cx.new(|cx| {
            let is = |action| now == Some(action);
            ContextMenu::new(window, cx)
                .check_entry(tr("Pick"), is(RebaseAction::Pick), Pick)
                .check_entry(tr("Edit"), is(RebaseAction::Edit), Edit)
                .check_entry(tr("Reword"), is(RebaseAction::Reword), Reword)
                .check_entry(tr("Squash"), is(RebaseAction::Squash), Squash)
                .check_entry(tr("Fixup"), is(RebaseAction::Fixup), Fixup)
                .check_entry(tr("Drop"), is(RebaseAction::Drop), Drop)
                .danger()
                .separator()
                .entry(tr("Move Up"), MoveUp)
                .icon(IconName::ArrowUp)
                .entry(tr("Move Down"), MoveDown)
                .icon(IconName::ArrowDown)
        });
        let focus = menu.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
                this.close_menu(menu, window, cx)
            }),
            cx.on_focus_out(&focus, window, {
                let menu = menu.clone();
                move |this, _, window, cx| this.close_menu(&menu, window, cx)
            }),
        ];
        window.focus(&focus);
        self.menu = Some(ActionMenu {
            menu,
            position,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    /// The menu is gone; the keyboard goes back to the list, unless it went elsewhere.
    fn close_menu(
        &mut self,
        menu: &Entity<ContextMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu.as_ref().is_none_or(|open| open.menu != *menu) {
            return;
        }
        if menu.focus_handle(cx).contains_focused(window, cx) {
            window.focus(&self.list_focus);
        }
        self.menu = None;
        cx.notify();
    }

    fn render_action(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let (label, color) = action_look(self.rows[index].action, &ui);
        div()
            .id(("rebase-action", index))
            .flex_none()
            .w(px(ACTION_WIDTH))
            .h(px(24.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(4.))
            .rounded(px(RADIUS_SM))
            .border_1()
            .border_color(ui.input_border)
            .bg(ui.input_background)
            .hover(move |style| style.border_color(ui.text_disabled))
            .cursor_pointer()
            .text_size(px(12.))
            .text_color(color)
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.open_actions(index, event.position(), window, cx);
            }))
            .child(div().flex_1().min_w_0().truncate().child(label))
            .child(icon(IconName::ChevronDown, ui.text_muted).size(px(11.)))
    }

    fn render_row(
        &self,
        index: usize,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let row = &self.rows[index];
        let dropped = row.action == RebaseAction::Drop;
        // A reword shows its new first line.
        let summary = match (row.action, &row.message) {
            (RebaseAction::Reword, Some(message)) => {
                message.lines().next().unwrap_or_default().to_string()
            }
            _ => row.summary.clone(),
        };
        let look = RowLook {
            selected: self.selected.contains(&index),
            focused,
        };
        let line = rows::row(("rebase-row", index), look, ui, cx)
            .h(px(ROW))
            .when(melds(row.action), |line| line.pl(px(8. + MELD)))
            .child(self.render_action(index, cx))
            .child(
                div()
                    .flex_none()
                    .font_family(theme::code_font())
                    .text_size(px(11.5))
                    .text_color(ui.text_muted)
                    .child(short(&row.oid).to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(dropped, |text| {
                        text.line_through().text_color(ui.text_disabled)
                    })
                    .when(melds(row.action), |text| text.text_color(ui.text_muted))
                    .child(summary.clone()),
            );
        // The list is upside down: a place over a row is after it in the model.
        let marker_above = self.drop_at == Some(index + 1);
        let marker_below = self.drop_at == Some(0) && index == 0;
        div()
            .relative()
            .child(self.row_mouse(line, index, summary, cx))
            .when(marker_above || marker_below, |row| {
                row.child(
                    div()
                        .absolute()
                        .left(px(8.))
                        .right(px(8.))
                        .h(px(2.))
                        .rounded(px(1.))
                        .bg(ui.accent)
                        .when(marker_above, |marker| marker.top(px(-1.)))
                        .when(marker_below, |marker| marker.bottom(px(-1.))),
                )
            })
    }

    /// Clicks, the menu and dragging of a row.
    fn row_mouse(
        &self,
        row: Stateful<gpui::Div>,
        index: usize,
        summary: String,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let dragged = DraggedRow {
            index,
            label: summary.into(),
        };
        row.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
            window.focus(&this.list_focus);
            let modifiers = event.modifiers();
            if modifiers.secondary() {
                this.toggle_selected(index, cx);
            } else {
                this.select(index, modifiers.shift, cx);
            }
        }))
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                this.open_actions(index, event.position, window, cx)
            }),
        )
        .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
        .on_drag_move(
            cx.listener(move |this, event: &DragMoveEvent<DraggedRow>, _, cx| {
                let bounds = event.bounds;
                if !bounds.contains(&event.event.position) {
                    return;
                }
                let above = event.event.position.y < bounds.center().y;
                let at = if above { index + 1 } else { index };
                if this.drop_at != Some(at) {
                    this.drop_at = Some(at);
                    cx.notify();
                }
            }),
        )
        .on_drop(cx.listener(|this, dragged: &DraggedRow, _, cx| this.drop_row(dragged.index, cx)))
    }

    fn render_message(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        if self.selected.len() != 1 {
            let title = tr("Select one commit");
            return ui::empty_state(
                IconName::Commit,
                title,
                tr("Its message shows up here."),
                ui,
            )
            .size_full()
            .into_any_element();
        }
        let editable = self.editing.is_some();
        let caption = match self.message_row().map(|at| self.rows[at].action) {
            Some(RebaseAction::Reword) => tr("New message"),
            Some(_) => tr("Message of the squashed commit"),
            None => tr("Message"),
        };
        let field = div()
            .id("rebase-message")
            // Esc in the field (with nothing selected in it) goes back to the list.
            .on_action(cx.listener(|this, _: &flux_editor::Cancel, window, _| {
                window.focus(&this.list_focus)
            }))
            .flex_1()
            .min_h_0()
            .rounded(px(RADIUS_MD))
            .border_1();
        let field = if editable {
            let focused = self.message.focus_handle(cx).is_focused(window);
            // The ring comes and goes with the focus.
            ui::focus_field(
                field
                    .pl_1()
                    .pt_1()
                    .bg(ui.input_background)
                    .child(self.message.clone()),
                "rebase-message-ring",
                focused,
                ui,
            )
            .into_any_element()
        } else {
            field
                .p_2()
                .border_color(ui.divider)
                .overflow_y_scroll()
                .font_family(theme::code_font())
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .children(self.rows.get(self.cursor).map(|row| row.full.clone()))
                .into_any_element()
        };
        div()
            .size_full()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.text_soft)
                    .child(caption),
            )
            .child(field)
            .into_any_element()
    }

    fn render_list(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let focused = self.list_focus.is_focused(window);
        let rows: Vec<_> = (0..self.rows.len())
            .rev()
            .map(|index| self.render_row(index, focused, cx))
            .collect();
        let list = div()
            .id("rebase-list")
            .key_context("RebaseList")
            .track_focus(&self.list_focus)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(true, false, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.step(false, false, cx)))
            .on_action(cx.listener(|this, _: &ExtendNext, _, cx| this.step(true, true, cx)))
            .on_action(cx.listener(|this, _: &ExtendPrevious, _, cx| this.step(false, true, cx)))
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| this.move_selected(true, cx)))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| this.move_selected(false, cx)))
            .on_action(cx.listener(|this, _: &FocusMessage, window, cx| {
                if this.editing.is_some() {
                    window.focus(&this.message.focus_handle(cx));
                }
            }));
        action_keys(list, cx)
            .flex_1()
            .min_w_0()
            .h_full()
            .p(px(6.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children(rows)
    }
}

/// p e r s f d: what becomes of the selected commits.
fn action_keys(list: Stateful<gpui::Div>, cx: &mut Context<RebaseDialog>) -> Stateful<gpui::Div> {
    list.on_action(cx.listener(|this, _: &Pick, _, cx| this.set_action(RebaseAction::Pick, cx)))
        .on_action(cx.listener(|this, _: &Edit, _, cx| this.set_action(RebaseAction::Edit, cx)))
        .on_action(cx.listener(|this, _: &Reword, window, cx| {
            this.set_action(RebaseAction::Reword, cx);
            if this.editing.is_some() {
                window.focus(&this.message.focus_handle(cx));
            }
        }))
        .on_action(cx.listener(|this, _: &Squash, _, cx| this.set_action(RebaseAction::Squash, cx)))
        .on_action(cx.listener(|this, _: &Fixup, _, cx| this.set_action(RebaseAction::Fixup, cx)))
        .on_action(cx.listener(|this, _: &Drop, _, cx| this.set_action(RebaseAction::Drop, cx)))
}

impl Render for RebaseDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        if self.drop_at.is_some() && !cx.has_active_drag() {
            self.drop_at = None;
        }
        let problem = problem(&self.rows);
        let onto = match (&self.onto_name, &self.onto) {
            (Some(name), _) => name.clone(),
            (None, Some(onto)) => short(onto).to_string(),
            (None, None) => tr("the root").to_string(),
        };
        let commits = trn(self.rows.len(), "{n} commit", "{n} commits");
        let what = trf("{0}: {1} onto {2}", &[&commits, &self.branch, &onto]);
        let room = ui::dialog_height(f32::MAX, window) - AROUND;
        let panes = div()
            .w_full()
            .h(px(HEIGHT.min(room.max(150.))))
            .flex()
            .rounded(px(10.))
            .border_1()
            .border_color(ui.divider)
            .bg(ui.island)
            .overflow_hidden()
            .child(self.render_list(window, cx))
            .child(
                div()
                    .flex_shrink()
                    .w(px(MESSAGE))
                    .min_w(px(160.))
                    .h_full()
                    .border_l_1()
                    .border_color(ui.divider)
                    .child(self.render_message(window, cx)),
            );
        let menu = self.menu.as_ref().map(|open| (&open.menu, open.position));
        Sheet::new(IconName::Branch, tr("Interactive Rebase"))
            .width(sheet::WIDE)
            .keys("RebaseDialog", &self.focus_handle)
            .child(sheet::note(what, &[&self.branch, &onto], ui))
            .child(panes)
            .aside(
                div()
                    .text_size(px(12.))
                    .text_color(ui.warning)
                    .children(problem.map(tr)),
            )
            .cancel(
                tr("Cancel"),
                cx.listener(|_, _, _, cx| cx.emit(DismissEvent)),
            )
            .button(
                SheetButton::main(
                    tr("Start Rebasing"),
                    cx.listener(|this, _: &ClickEvent, window, cx| this.start(window, cx)),
                )
                .enabled(problem.is_none()),
            )
            .draw(window, cx)
            .on_action(cx.listener(|this, _: &Start, window, cx| this.start(window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .child(ContextMenu::slot("rebase-menu", menu))
    }
}
