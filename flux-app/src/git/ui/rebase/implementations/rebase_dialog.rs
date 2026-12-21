use flux_core::Rope;
use flux_git::RebaseAction;
use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, DragMoveEvent, EventEmitter, FocusHandle, Focusable,
    FontWeight, Render, ScrollHandle, WeakEntity, Window, div, px,
};

use crate::base::components::{self as ui, RADIUS_MD, RADIUS_SM};
use crate::base::theme::{self, Theme};
use crate::editor::rename::difference;
use crate::editor::{Editor, EditorEvent};
use crate::git::model::rebase::{
    Loaded, Rewrite, melds, move_row_to, move_rows, plan_of, problem, run_of, set_action, short,
};
use crate::git::push_dialog::{age, now_seconds};
use crate::git::ui::rebase::{
    Dismiss, DraggedRow, Drop, Edit, ExtendNext, ExtendPrevious, Fixup, FocusMessage, MoveDown,
    MoveUp, Pick, RebaseDialog, Reword, SelectNext, SelectPrevious, Squash, Start, action_badge,
    rewrite,
};
use crate::i18n::{tr, trf, trn};
use crate::workspace::Workspace;

const WIDTH: f32 = 780.;

const LIST_HEIGHT: f32 = 300.;

const MESSAGE_HEIGHT: f32 = 120.;

const ROW_HEIGHT: f32 = 28.;

const ACTION_WIDTH: f32 = 64.;

// --- The interactive rebase dialog ---

impl EventEmitter<DismissEvent> for RebaseDialog {}

impl RebaseDialog {
    pub(in crate::git::ui::rebase) fn new(
        workspace: WeakEntity<Workspace>,
        repo: usize,
        branch: String,
        loaded: Loaded,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let message = cx.new(|cx| Editor::message(tr("Commit Message"), window, cx));
        let subscriptions = vec![cx.subscribe(&message, |this, _, event: &EditorEvent, cx| {
            if matches!(event, EditorEvent::Edited) {
                this.store_message(cx);
            }
        })];
        let focus_handle = cx.focus_handle();
        let list_focus = cx.focus_handle();
        let mut subscriptions = subscriptions;
        subscriptions.push(cx.on_focus(&focus_handle, window, |this, window, _| {
            window.focus(&this.list_focus)
        }));
        let mut dialog = Self {
            workspace,
            repo,
            branch,
            onto: loaded.onto,
            rows: loaded.rows,
            selected: vec![0],
            cursor: 0,
            anchor: 0,
            message,
            editing: None,
            drop_at: None,
            focus_handle,
            list_focus,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        dialog.load_message(cx);
        dialog
    }

    /// The row whose message the field edits for the selection: a reword, or the holder of a
    /// squash run's message.
    fn message_row(&self) -> Option<usize> {
        let &[at] = self.selected.as_slice() else {
            return None;
        };
        let row = self.rows.get(at)?;
        match row.action {
            RebaseAction::Reword => Some(at),
            RebaseAction::Squash | RebaseAction::Fixup => {
                let (_, members) = run_of(&self.rows, at)?;
                members
                    .into_iter()
                    .filter(|&at| self.rows[at].action == RebaseAction::Squash)
                    .min()
            }
            _ => None,
        }
    }

    /// The field's text goes to its row.
    fn store_message(&mut self, cx: &mut Context<Self>) {
        let Some(oid) = &self.editing else {
            return;
        };
        let text = self.message.read(cx).document().text().to_string();
        if let Some(row) = self.rows.iter_mut().find(|row| &row.oid == oid)
            && row.message.as_deref() != Some(text.as_str())
        {
            row.message = Some(text);
            row.edited = true;
            cx.notify();
        }
    }

    /// The field shows the message of the selection's row, if it has one.
    fn load_message(&mut self, cx: &mut Context<Self>) {
        let row = self.message_row();
        let oid = row.map(|at| self.rows[at].oid.clone());
        let text = row
            .and_then(|at| self.rows[at].message.clone())
            .unwrap_or_default();
        self.editing = None;
        self.message.update(cx, |editor, cx| {
            let new = Rope::from_str(&text);
            if let Some((range, text)) = difference(editor.document_mut().text(), &new) {
                editor.replace_ranges(vec![(range, text)], cx);
                editor
                    .document_mut()
                    .set_selection(flux_core::Selection::point(0));
                editor.set_scroll_offset(gpui::point(0., 0.));
                editor.clear_autoscroll();
                cx.notify();
            }
        });
        self.editing = oid;
        cx.notify();
    }

    fn select(&mut self, at: usize, extend: bool, cx: &mut Context<Self>) {
        if self.rows.is_empty() {
            return;
        }
        let at = at.min(self.rows.len() - 1);
        self.cursor = at;
        if extend {
            let (from, to) = (self.anchor.min(at), self.anchor.max(at));
            self.selected = (from..=to).collect();
        } else {
            self.anchor = at;
            self.selected = vec![at];
        }
        self.scroll.scroll_to_item(at);
        self.load_message(cx);
    }

    fn toggle_selected(&mut self, at: usize, cx: &mut Context<Self>) {
        match self.selected.iter().position(|&s| s == at) {
            Some(pos) if self.selected.len() > 1 => {
                self.selected.remove(pos);
            }
            Some(_) => {}
            None => {
                self.selected.push(at);
                self.selected.sort_unstable();
            }
        }
        self.cursor = at;
        self.anchor = at;
        self.load_message(cx);
    }

    fn step(&mut self, down: bool, extend: bool, cx: &mut Context<Self>) {
        let at = if down {
            (self.cursor + 1).min(self.rows.len().saturating_sub(1))
        } else {
            self.cursor.saturating_sub(1)
        };
        self.select(at, extend, cx);
    }

    fn set_action(&mut self, action: RebaseAction, cx: &mut Context<Self>) {
        set_action(&mut self.rows, &self.selected, action);
        self.load_message(cx);
    }

    fn move_selected(&mut self, up: bool, cx: &mut Context<Self>) {
        if let Some(moved) = move_rows(&mut self.rows, &self.selected, up) {
            let shift = |at: usize| if up { at - 1 } else { at + 1 };
            self.cursor = shift(self.cursor);
            self.anchor = shift(self.anchor);
            self.selected = moved;
            self.scroll.scroll_to_item(self.cursor);
            self.load_message(cx);
        }
    }

    fn drop_row(&mut self, from: usize, cx: &mut Context<Self>) {
        let Some(to) = self.drop_at.take() else {
            return;
        };
        let at = move_row_to(&mut self.rows, from, to);
        self.select(at, false, cx);
    }

    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if problem(&self.rows).is_some() {
            return;
        }
        let plan = plan_of(&self.rows);
        let count = self.rows.len();
        let Some(oldest) = plan.first().map(|entry| entry.oid.clone()) else {
            return;
        };
        let (repo, onto) = (self.repo, self.onto.clone());
        cx.emit(DismissEvent);
        self.workspace
            .update(cx, |workspace, cx| {
                rewrite(
                    workspace,
                    repo,
                    oldest,
                    Rewrite::Interactive { count },
                    move |repo| {
                        flux_git::rebase::interactive_rebase(repo, onto.as_deref(), &plan, true)
                    },
                    window,
                    cx,
                )
            })
            .ok();
    }

    // --- Rendering ---

    fn render_toolbar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let focus = self.list_focus.clone();
        let button = |id: &'static str,
                      label: &'static str,
                      action: RebaseAction,
                      key: Box<dyn gpui::Action>,
                      cx: &mut Context<Self>| {
            let keys = ui::shortcut_in(key.as_ref(), &focus, window, cx);
            ui::text_button(id, tr(label), false, ui)
                .tooltip(ui::tooltip(tr(label), keys))
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.set_action(action, cx)),
                )
        };
        let mover = |id: &'static str,
                     icon: crate::base::icons::IconName,
                     label: &'static str,
                     up: bool,
                     key: Box<dyn gpui::Action>,
                     cx: &mut Context<Self>| {
            let keys = ui::shortcut_in(key.as_ref(), &focus, window, cx);
            ui::icon_button(id, icon, ui)
                .tooltip(ui::tooltip(tr(label), keys))
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.move_selected(up, cx)),
                )
        };
        div()
            .flex()
            .items_center()
            .gap_1p5()
            .child(button(
                "rebase-pick",
                "Pick",
                RebaseAction::Pick,
                Box::new(Pick),
                cx,
            ))
            .child(button(
                "rebase-edit",
                "Edit",
                RebaseAction::Edit,
                Box::new(Edit),
                cx,
            ))
            .child(button(
                "rebase-reword",
                "Reword",
                RebaseAction::Reword,
                Box::new(Reword),
                cx,
            ))
            .child(button(
                "rebase-squash",
                "Squash",
                RebaseAction::Squash,
                Box::new(Squash),
                cx,
            ))
            .child(button(
                "rebase-fixup",
                "Fixup",
                RebaseAction::Fixup,
                Box::new(Fixup),
                cx,
            ))
            .child(button(
                "rebase-drop",
                "Drop",
                RebaseAction::Drop,
                Box::new(Drop),
                cx,
            ))
            .child(div().flex_1())
            .child(mover(
                "rebase-up",
                crate::base::icons::IconName::ArrowUp,
                "Move Up",
                true,
                Box::new(MoveUp),
                cx,
            ))
            .child(mover(
                "rebase-down",
                crate::base::icons::IconName::ArrowDown,
                "Move Down",
                false,
                Box::new(MoveDown),
                cx,
            ))
    }

    fn render_row(
        &self,
        index: usize,
        focused: bool,
        now: i64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let row = &self.rows[index];
        let selected = self.selected.contains(&index);
        let dropped = row.action == RebaseAction::Drop;
        let (label, color) = action_badge(row.action, &ui);
        // A reword shows its new first line.
        let summary = match (row.action, &row.message) {
            (RebaseAction::Reword, Some(message)) => {
                message.lines().next().unwrap_or_default().to_string()
            }
            _ => row.summary.clone(),
        };
        let dragged = DraggedRow {
            index,
            label: summary.clone().into(),
        };
        let marker_above = self.drop_at == Some(index);
        let marker_below = self.drop_at == Some(index + 1) && index + 1 == self.rows.len();
        div()
            .px_1()
            .relative()
            .child(
                div()
                    .id(("rebase-row", index))
                    .h(px(ROW_HEIGHT))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(RADIUS_SM))
                    .cursor_pointer()
                    .map(|row| match (selected, focused) {
                        (true, true) => row.bg(ui.list_selected),
                        (true, false) => row.bg(ui.list_selected_inactive),
                        _ => row.hover(move |style| style.bg(ui.hover)),
                    })
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        window.focus(&this.list_focus);
                        let modifiers = event.modifiers();
                        if modifiers.secondary() {
                            this.toggle_selected(index, cx);
                        } else {
                            this.select(index, modifiers.shift, cx);
                        }
                    }))
                    .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
                    .on_drag_move(cx.listener(
                        move |this, event: &DragMoveEvent<DraggedRow>, _, cx| {
                            let bounds = event.bounds;
                            let y = event.event.position.y;
                            if !bounds.contains(&event.event.position) {
                                return;
                            }
                            let at = if y < bounds.center().y {
                                index
                            } else {
                                index + 1
                            };
                            if this.drop_at != Some(at) {
                                this.drop_at = Some(at);
                                cx.notify();
                            }
                        },
                    ))
                    .on_drop(cx.listener(|this, dragged: &DraggedRow, _, cx| {
                        this.drop_row(dragged.index, cx)
                    }))
                    .child(
                        div()
                            .flex_none()
                            .w(px(ACTION_WIDTH))
                            .child(ui::badge(label, color)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .font_family(theme::code_font())
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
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
                            .child(summary),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
                            .child(format!("{}, {}", row.author, age(now, row.time))),
                    ),
            )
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

    fn render_message(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let editable = self.editing.is_some();
        let caption = match self.message_row().map(|at| self.rows[at].action) {
            Some(RebaseAction::Reword) => tr("New message"),
            Some(_) => tr("Message of the squashed commit"),
            None if self.selected.len() == 1 => tr("Message"),
            None => tr("Select one commit to see its message"),
        };
        let focused = self.message.focus_handle(cx).is_focused(window);
        let preview = (!editable && self.selected.len() == 1)
            .then(|| self.rows.get(self.cursor).map(|row| row.full.clone()))
            .flatten();
        let field = div()
            .id("rebase-message")
            // Esc in the field (with nothing selected in it) goes back to the list.
            .on_action(cx.listener(|this, _: &crate::editor::Cancel, window, _| {
                window.focus(&this.list_focus)
            }))
            .h(px(MESSAGE_HEIGHT))
            .rounded(px(RADIUS_MD))
            .border_1();
        let field = if editable {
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
                .children(preview)
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(ui::section_label(caption, ui))
            .child(field)
    }
}

// The dialog's focus contains the list's and the message field's: moving between them doesn't
// count as leaving the dialog.
impl Focusable for RebaseDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for RebaseDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        if self.drop_at.is_some() && !cx.has_active_drag() {
            self.drop_at = None;
        }
        let focused = self.list_focus.is_focused(window);
        let now = now_seconds();
        let rows: Vec<_> = (0..self.rows.len())
            .map(|index| self.render_row(index, focused, now, cx))
            .collect();
        let problem = problem(&self.rows);
        let onto = match &self.onto {
            Some(onto) => short(onto).to_string(),
            None => tr("the root").to_string(),
        };
        ui::popover(ui)
            .key_context("RebaseDialog")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &Start, window, cx| this.start(window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .w(px(WIDTH))
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(trn(
                        self.rows.len(),
                        "Rebasing {n} commit",
                        "Rebasing {n} commits",
                    )))
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
                            .child(trf("{0} onto {1}", &[&self.branch, &onto])),
                    ),
            )
            .child(self.render_toolbar(window, cx))
            .child(
                div()
                    .id("rebase-list")
                    .key_context("RebaseList")
                    .track_focus(&self.list_focus)
                    .on_action(
                        cx.listener(|this, _: &SelectNext, _, cx| this.step(true, false, cx)),
                    )
                    .on_action(
                        cx.listener(|this, _: &SelectPrevious, _, cx| this.step(false, false, cx)),
                    )
                    .on_action(cx.listener(|this, _: &ExtendNext, _, cx| this.step(true, true, cx)))
                    .on_action(
                        cx.listener(|this, _: &ExtendPrevious, _, cx| this.step(false, true, cx)),
                    )
                    .on_action(
                        cx.listener(|this, _: &Pick, _, cx| {
                            this.set_action(RebaseAction::Pick, cx)
                        }),
                    )
                    .on_action(
                        cx.listener(|this, _: &Edit, _, cx| {
                            this.set_action(RebaseAction::Edit, cx)
                        }),
                    )
                    .on_action(cx.listener(|this, _: &Reword, window, cx| {
                        this.set_action(RebaseAction::Reword, cx);
                        if this.editing.is_some() {
                            window.focus(&this.message.focus_handle(cx));
                        }
                    }))
                    .on_action(cx.listener(|this, _: &Squash, _, cx| {
                        this.set_action(RebaseAction::Squash, cx)
                    }))
                    .on_action(cx.listener(|this, _: &Fixup, _, cx| {
                        this.set_action(RebaseAction::Fixup, cx)
                    }))
                    .on_action(
                        cx.listener(|this, _: &Drop, _, cx| {
                            this.set_action(RebaseAction::Drop, cx)
                        }),
                    )
                    .on_action(cx.listener(|this, _: &MoveUp, _, cx| this.move_selected(true, cx)))
                    .on_action(
                        cx.listener(|this, _: &MoveDown, _, cx| this.move_selected(false, cx)),
                    )
                    .on_action(cx.listener(|this, _: &FocusMessage, window, cx| {
                        if this.editing.is_some() {
                            window.focus(&this.message.focus_handle(cx));
                        }
                    }))
                    .h(px(LIST_HEIGHT))
                    .py_1()
                    .rounded(px(RADIUS_MD))
                    .border_1()
                    .border_color(ui.divider)
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(rows),
            )
            .child(self.render_message(window, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(theme::TEXT_SM))
                            .map(|line| match problem {
                                Some(problem) => line.text_color(ui.warning).child(tr(problem)),
                                None => line.child(ui::hint_bar(
                                    &[("⌥⇧↑", tr("move")), ("⇥", tr("message"))],
                                    ui,
                                )),
                            }),
                    )
                    .child(
                        ui::text_button("rebase-cancel", tr("Cancel"), false, ui)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                    )
                    .child(
                        ui::primary_button(
                            "rebase-start",
                            tr("Start Rebasing"),
                            problem.is_none(),
                            ui,
                        )
                        .tooltip(ui::tooltip(tr("Start Rebasing"), Some("⌘↵".into())))
                        .when(problem.is_none(), |button| {
                            button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.start(window, cx)
                            }))
                        }),
                    ),
            )
    }
}
