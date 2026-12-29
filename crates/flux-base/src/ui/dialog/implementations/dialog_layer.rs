use std::collections::VecDeque;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    App, ClickEvent, ClipboardItem, Context, Entity, FocusHandle, Focusable, IntoElement,
    PromptLevel, PromptResponse, Render, ScrollHandle, SharedString, Window, div, px,
};

use crate::api::ButtonRole;
use crate::components as ui;
use crate::i18n::{tr, trf};
use crate::icons::{IconName, file_icon, icon};
use crate::motion;
use crate::sheet::{self, Sheet, SheetButton, SheetTone};
use crate::theme::{self, Theme, UiColors};
use crate::ui::dialog::{
    Answered, Backdrop, Cancel, Confirm, CopyDetails, Dialog, DialogLayer, LAYERS, NextButton,
    PressDanger, PreviousButton, Queued, REATTACH, Reattach, Request, Ticket,
};

/// The list of files shows seven rows and scrolls beyond them.
const FILES_HEIGHT: f32 = 212.;

const LISTED_FILES: usize = 200;

/// The details scroll beyond this height.
const DETAILS_HEIGHT: f32 = 220.;

const DETAILS_LINE: f32 = 18.;

/// The answer of a dialog closed by Esc without a Cancel button.
const DISMISSED: usize = usize::MAX;

impl DialogLayer {
    pub(in crate::ui::dialog) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            queue: VecDeque::new(),
            restore_focus: None,
            selected: None,
            dont_ask_again: false,
            unfolded: false,
            details_scroll: ScrollHandle::new(),
            copied: ui::Copied::default(),
            backdrop: Backdrop {
                from: 0.,
                to: 0.,
                since: Instant::now(),
            },
            leaving: None,
            exit_ticket: None,
        }
    }

    pub(in crate::ui::dialog) fn push(
        &mut self,
        request: Request,
        ticket: Entity<Ticket>,
        focused: Option<FocusHandle>,
        cx: &mut Context<Self>,
    ) {
        if self.queue.is_empty() {
            self.restore_focus = focused.filter(|focus| *focus != self.focus_handle);
            self.selected = request.dialog.default_button();
            self.dont_ask_again = false;
            self.unfolded = false;
            // A dialog during the last one's exit: the new ticket takes the slot.
            self.exit_ticket = None;
            if motion::enabled() {
                self.backdrop.set(1.);
            } else {
                self.backdrop = Backdrop {
                    from: 1.,
                    to: 1.,
                    since: Instant::now(),
                };
            }
        }
        self.queue.push_back(Queued {
            dialog: request.dialog,
            ticket,
            dont_ask_again: request.dont_ask_again,
        });
        cx.notify();
    }

    pub(in crate::ui::dialog) fn answer(
        &mut self,
        button: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(shown) = self.queue.pop_front() else {
            return;
        };
        shown.dont_ask_again.set(self.dont_ask_again);
        let animate = motion::enabled();
        self.leaving = animate.then(|| {
            motion::Leaving::new(Answered {
                dialog: shown.dialog.clone(),
                selected: self.selected,
                dont_ask_again: self.dont_ask_again,
                unfolded: self.unfolded,
                key: shown.ticket.entity_id().as_u64(),
            })
        });
        // gpui sends the answer, empties its slot and focuses what was focused when the ticket came.
        shown
            .ticket
            .update(cx, |_, cx| cx.emit(PromptResponse(button)));
        self.dont_ask_again = false;
        self.unfolded = false;
        self.details_scroll = ScrollHandle::new();
        self.copied = ui::Copied::default();
        self.selected = self
            .queue
            .front()
            .and_then(|next| next.dialog.default_button());
        let more = !self.queue.is_empty();
        let restore = if more {
            None
        } else {
            self.backdrop.set(0.);
            self.restore_focus.take()
        };
        let window_id = window.window_handle().window_id();
        // After gpui's handling of the answer.
        window.defer(cx, move |window, cx| {
            if more {
                REATTACH.with_borrow_mut(|reattach| *reattach = Some(Reattach::Next));
                drop(window.prompt(PromptLevel::Info, "", None, &[tr("OK")], cx));
                return;
            }
            if let Some(focus) = &restore {
                window.focus(focus);
            }
            if !animate {
                LAYERS.with_borrow_mut(|layers| layers.remove(&window_id));
                window.refresh();
                return;
            }
            // Back into the slot for the exit, the focus staying where it is.
            REATTACH.with_borrow_mut(|reattach| *reattach = Some(Reattach::Exit(restore)));
            drop(window.prompt(PromptLevel::Info, "", None, &[tr("OK")], cx));
        });
        if !more && animate {
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor()
                    .timer(motion::EXIT.duration().max(motion::FADE.duration()))
                    .await;
                this.update_in(cx, |this, window, cx| this.exited(window, cx))
                    .ok();
            })
            .detach();
        }
        cx.notify();
    }

    /// The last dialog's exit has ended: the layer leaves gpui's slot, unless a new dialog came.
    fn exited(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leaving = None;
        let Some(ticket) = self.exit_ticket.take() else {
            return;
        };
        if !self.queue.is_empty() {
            return;
        }
        LAYERS.with_borrow_mut(|layers| layers.remove(&window.window_handle().window_id()));
        window.refresh();
        // gpui focuses what was focused when the ticket came; the user may have moved on since.
        let focused = window
            .focused(cx)
            .filter(|focused| *focused != self.focus_handle);
        ticket.update(cx, |_, cx| cx.emit(PromptResponse(0)));
        if let Some(focused) = focused {
            window.defer(cx, move |window, _| window.focus(&focused));
        }
    }

    fn shown(&self) -> Option<&Dialog> {
        self.queue.front().map(|queued| &queued.dialog)
    }

    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(button) = self.selected {
            self.answer(button, window, cx);
        }
    }

    fn cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        let button = self
            .shown()
            .map(|dialog| dialog.cancel_button().unwrap_or(DISMISSED));
        if let Some(button) = button {
            self.answer(button, window, cx);
        }
    }

    fn press_danger(&mut self, _: &PressDanger, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(button) = self.shown().and_then(Dialog::danger_button) {
            self.answer(button, window, cx);
        }
    }

    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(dialog) = self.shown() else {
            return;
        };
        let (left, right) = dialog.display_order();
        let order: Vec<usize> = left.into_iter().chain(right).collect();
        if order.is_empty() {
            return;
        }
        let at = self
            .selected
            .and_then(|selected| order.iter().position(|&index| index == selected))
            .unwrap_or(0) as isize;
        let next = (at + delta).rem_euclid(order.len() as isize) as usize;
        self.selected = Some(order[next]);
        cx.notify();
    }

    fn copy_details(&mut self, _: &CopyDetails, _: &mut Window, cx: &mut Context<Self>) {
        let text = self.shown().and_then(|dialog| {
            let files = dialog.files.iter().map(|file| file.path.as_ref());
            let files = files.collect::<Vec<_>>().join("\n");
            let details = dialog.details.clone();
            details
                .or((!files.is_empty()).then(|| files.into()))
                .or(dialog.message.clone())
        });
        if let Some(text) = text {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
            self.copied.now(cx);
        }
    }

    /// The button `index` of `dialog`, with the ring while it is the `selected` one.
    fn button(
        &self,
        dialog: &Dialog,
        index: usize,
        left: bool,
        selected: Option<usize>,
        cx: &mut Context<Self>,
    ) -> SheetButton {
        let button = &dialog.buttons[index];
        let press =
            cx.listener(move |this, _: &ClickEvent, window, cx| this.answer(index, window, cx));
        let main = button.role == ButtonRole::Primary || dialog.main_danger() == Some(index);
        let drawn = if main {
            SheetButton::main(button.label.clone(), press)
        } else {
            SheetButton::new(button.label.clone(), press)
        };
        let drawn = drawn.ring(selected == Some(index));
        let drawn = if button.role == ButtonRole::Danger {
            drawn.danger()
        } else {
            drawn
        };
        if left { drawn.left() } else { drawn }
    }

    /// The details of a dialog; folded ones — a line that opens them.
    fn render_details(
        &self,
        details: &SharedString,
        unfolded: Option<bool>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let copy = ui::copy_button("dialog-copy", &self.copied, ui)
            .h(px(22.))
            .px(px(8.))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.copy_details(&CopyDetails, window, cx)
            }));
        let Some(unfolded) = unfolded else {
            let copy = copy.bg(ui.elevated);
            return self
                .details_text(details, ui)
                .child(div().absolute().top(px(6.)).right(px(6.)).child(copy));
        };
        let chevron = if unfolded {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        let line = div()
            .id("dialog-details-line")
            .h_full()
            .flex()
            .items_center()
            .gap_1()
            .cursor_pointer()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
            .hover(|line| line.text_color(ui.foreground))
            .child(icon(chevron, ui.text_muted).size(px(12.)))
            .child(tr("Details"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.unfolded = !this.unfolded;
                cx.notify();
            }));
        let line = div()
            .h(px(22.))
            .flex()
            .items_center()
            .justify_between()
            .child(line)
            .when(unfolded, |line| line.child(copy));
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(line)
            .when(unfolded, |column| {
                column.child(self.details_text(details, ui))
            })
    }

    fn details_text(&self, details: &SharedString, ui: UiColors) -> gpui::Div {
        let lines = details.lines().map(|line| {
            div()
                .min_h(px(DETAILS_LINE))
                .line_height(px(DETAILS_LINE))
                .child(line.to_string())
        });
        div()
            .relative()
            .rounded(px(ui::RADIUS_SM))
            .bg(ui.hover)
            .child(
                div()
                    .id("dialog-details")
                    .max_h(px(DETAILS_HEIGHT))
                    .overflow_y_scroll()
                    .track_scroll(&self.details_scroll)
                    .px_3()
                    .py(px(10.))
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_soft)
                    .children(lines),
            )
    }
}

impl Focusable for DialogLayer {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl DialogLayer {
    /// The card of `dialog`, with `selected` focused, the checkbox as `dont_ask_again` and the folded details as
    /// `unfolded`.
    fn render_card(
        &self,
        dialog: &Dialog,
        selected: Option<usize>,
        dont_ask_again: bool,
        unfolded: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let ui = Theme::ui(cx);
        let (glyph, tone) = match dialog.level {
            PromptLevel::Info => (IconName::Info, SheetTone::Action),
            PromptLevel::Warning => (IconName::Warning, SheetTone::Question),
            PromptLevel::Critical => (IconName::Error, SheetTone::Error),
        };
        let width = if dialog.details.is_some() && !dialog.folded {
            sheet::MIDDLE
        } else {
            sheet::WIDTH
        };
        let paragraphs = dialog.message.iter().flat_map(|message| {
            message
                .split("\n\n")
                .map(|paragraph| sheet::text(paragraph.to_string(), ui))
        });
        let unfolded = dialog.folded.then_some(unfolded);
        let details = dialog
            .details
            .as_ref()
            .map(|details| self.render_details(details, unfolded, ui, cx));
        let dont_ask = dialog.dont_ask_again.then(|| {
            sheet::check(
                "dialog-dont-ask",
                tr("Don’t ask again"),
                None,
                dont_ask_again,
                ui,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.dont_ask_again = !this.dont_ask_again;
                cx.notify();
            }))
        });
        let mut card = Sheet::new(dialog.icon.unwrap_or(glyph), dialog.title.clone())
            .tone(tone)
            .width(width)
            .children(paragraphs)
            .children(points(dialog, ui))
            .children(files(dialog, ui))
            .children(details)
            .children(dont_ask);
        if let Some(cancel) = dialog
            .cancel_button()
            .or(dialog.buttons.is_empty().then_some(DISMISSED))
        {
            card =
                card.on_close(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.answer(cancel, window, cx)
                }));
        }
        let (left, right) = dialog.display_order();
        for index in left {
            card = card.button(self.button(dialog, index, true, selected, cx));
        }
        for index in right {
            card = card.button(self.button(dialog, index, false, selected, cx));
        }
        card.draw(window, cx)
    }

    /// A card in its place: in the middle of the window. Cards are placed alone, so one leaving and the next coming
    /// overlap.
    fn place(card: impl IntoElement) -> gpui::Div {
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(card)
    }
}

/// The framed list of the files, the first [`LISTED_FILES`] of them.
fn files(dialog: &Dialog, ui: UiColors) -> Option<impl IntoElement> {
    if dialog.files.is_empty() {
        return None;
    }
    let rows = dialog.files.iter().take(LISTED_FILES).map(|file| {
        let (dir, name) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
        sheet::list_row()
            .child(file_icon(name, &ui).render().size(px(14.)).flex_none())
            .child(div().min_w_0().truncate().child(name.to_string()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(ui.text_muted)
                    .child(dir.to_string()),
            )
            .children(file.mark.clone().map(|(letter, color)| {
                div()
                    .flex_none()
                    .font_family(theme::code_font())
                    .text_size(px(11.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(color)
                    .child(letter)
            }))
            .into_any_element()
    });
    let hidden = dialog.files.len().saturating_sub(LISTED_FILES);
    let more = (hidden > 0).then(|| {
        sheet::list_row()
            .text_color(ui.text_muted)
            .child(trf("and {0} more", &[&hidden]))
            .into_any_element()
    });
    let rows: Vec<_> = rows.chain(more).collect();
    Some(sheet::list("dialog-files", rows, ui).max_h(px(FILES_HEIGHT)))
}

/// The lines with an icon under the message (a plugin's permissions).
fn points(dialog: &Dialog, ui: UiColors) -> Option<gpui::Div> {
    if dialog.points.is_empty() {
        return None;
    }
    let lines = dialog.points.iter().map(|point| {
        let (glyph, text) = if point.warning {
            (ui.warning, ui.warning)
        } else {
            (ui.accent_text, ui.foreground)
        };
        div()
            .flex()
            .items_start()
            .gap_2()
            .child(
                div()
                    .flex_none()
                    .pt(px(2.))
                    .child(icon(point.icon, glyph).size(px(14.))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(text)
                    .child(point.text.clone()),
            )
    });
    Some(div().flex().flex_col().gap_1().children(lines))
}

impl Render for DialogLayer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        if self.leaving.as_ref().is_some_and(|leaving| leaving.done()) {
            self.leaving = None;
        }
        let shown = self
            .queue
            .front()
            .map(|queued| (queued.dialog.clone(), queued.ticket.entity_id().as_u64()));
        let backdrop = self.backdrop.value();
        if backdrop != self.backdrop.to {
            window.request_animation_frame();
        }
        let mut root = div()
            .id("dialog-layer")
            .key_context("Dialog")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(Self::cancel))
            .on_action(cx.listener(Self::press_danger))
            .on_action(cx.listener(|this, _: &NextButton, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &PreviousButton, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(Self::copy_details))
            .absolute()
            .size_full()
            .font_family(theme::ui_font())
            .text_size(px(theme::TEXT_MD))
            .text_color(ui.foreground);
        let backdrop = div()
            .absolute()
            .size_full()
            .bg(ui.backdrop)
            .opacity(backdrop);
        root = if shown.is_some() {
            // Modal: the window under the dialog takes no clicks, scrolls or hovers.
            root.child(backdrop.occlude())
        } else {
            root.child(motion::inert(backdrop))
        };
        if let Some(leaving) = &self.leaving {
            let progress = leaving.progress(window);
            let answered = &leaving.value;
            let card = self.render_card(
                &answered.dialog,
                answered.selected,
                answered.dont_ask_again,
                answered.unfolded,
                window,
                cx,
            );
            let card = div().id(("dialog-leaving", answered.key)).child(card);
            root = root.child(motion::inert(Self::place(motion::leaving_style(
                card,
                progress,
                (0.5, 0.),
            ))));
        }
        if let Some((dialog, key)) = shown {
            let card = self.render_card(
                &dialog,
                self.selected,
                self.dont_ask_again,
                self.unfolded,
                window,
                cx,
            );
            root = root.child(Self::place(
                motion::Appear::dialog().apply(("dialog", key), card),
            ));
        }
        root
    }
}
