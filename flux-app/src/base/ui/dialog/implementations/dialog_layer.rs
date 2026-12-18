use std::collections::VecDeque;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    App, ClickEvent, ClipboardItem, Context, Entity, FocusHandle, Focusable, FontWeight,
    IntoElement, PromptLevel, PromptResponse, Render, ScrollHandle, SharedString, Window, div, px,
};

use crate::base::api::ButtonRole;
use crate::base::components::{self as ui, CheckState, RADIUS_MD};
use crate::base::icons::{IconName, icon};
use crate::base::motion;
use crate::base::theme::{self, Theme, UiColors};
use crate::base::ui::dialog::{
    Answered, Backdrop, Cancel, Confirm, CopyDetails, Dialog, DialogButton, DialogLayer, LAYERS,
    NextButton, PressDanger, PreviousButton, Queued, REATTACH, Reattach, Request, Ticket,
};
use crate::i18n::tr;

/// Width of a dialog, and of one with details.
const WIDTH: f32 = 420.;

const WIDE: f32 = 560.;

/// The details scroll beyond this height.
const DETAILS_HEIGHT: f32 = 220.;

/// The dialog's top edge: under the title bar, a little lower, as a sheet.
const TOP: f32 = ui::TITLE_BAR_HEIGHT + 64.;

/// The answer of a dialog closed by Esc without a Cancel button.
const DISMISSED: usize = usize::MAX;

impl DialogLayer {
    pub(in crate::base::ui::dialog) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            queue: VecDeque::new(),
            restore_focus: None,
            selected: None,
            dont_ask_again: false,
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

    pub(in crate::base::ui::dialog) fn push(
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

    pub(in crate::base::ui::dialog) fn answer(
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
                key: shown.ticket.entity_id().as_u64(),
            })
        });
        // gpui sends the answer, empties its slot and focuses what was focused when the ticket came.
        shown
            .ticket
            .update(cx, |_, cx| cx.emit(PromptResponse(button)));
        self.dont_ask_again = false;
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
        let text = self
            .shown()
            .and_then(|dialog| dialog.details.clone().or(dialog.message.clone()));
        if let Some(text) = text {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
            self.copied.now(cx);
        }
    }

    fn render_button(
        &self,
        index: usize,
        button: &DialogButton,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let id = ("dialog-button", index);
        let element = match button.role {
            ButtonRole::Primary => ui::primary_button(id, button.label.clone(), true, ui),
            ButtonRole::Danger => ui::text_button(id, button.label.clone(), true, ui),
            ButtonRole::Normal | ButtonRole::Cancel => {
                ui::text_button(id, button.label.clone(), false, ui)
            }
        };
        let element = element.h(px(28.)).px(px(14.)).text_size(px(theme::TEXT_MD));
        // The ring moves with ← → and Tab: it comes in around the next button as the last fades.
        ui::focus_halo(element, ("dialog-button-ring", index), selected, ui).on_click(
            cx.listener(move |this, _: &ClickEvent, window, cx| this.answer(index, window, cx)),
        )
    }

    fn render_details(
        &self,
        details: &SharedString,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .relative()
            .mt_3()
            .rounded(px(RADIUS_MD))
            .border_1()
            .border_color(ui.input_border)
            .bg(ui.island)
            .child(
                div()
                    .id("dialog-details")
                    .max_h(px(DETAILS_HEIGHT))
                    .overflow_y_scroll()
                    .track_scroll(&self.details_scroll)
                    .px_3()
                    .py_2()
                    .pr(px(64.))
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.foreground)
                    .children(
                        details
                            .lines()
                            .map(|line| div().min_h(px(16.)).child(line.to_string())),
                    ),
            )
            .child(
                div().absolute().top(px(6.)).right(px(6.)).child(
                    ui::copy_button("dialog-copy", &self.copied, ui)
                        .h(px(22.))
                        .px(px(8.))
                        .bg(ui.elevated)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.copy_details(&CopyDetails, window, cx)
                        })),
                ),
            )
    }
}

impl Focusable for DialogLayer {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl DialogLayer {
    /// The card of `dialog`, with `selected` focused and the checkbox as `dont_ask_again`.
    fn render_card(
        &self,
        dialog: &Dialog,
        selected: Option<usize>,
        dont_ask_again: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let ui = Theme::ui(cx);
        let (glyph, color) = match dialog.level {
            PromptLevel::Info => (IconName::Info, ui.info),
            PromptLevel::Warning => (IconName::Warning, ui.warning),
            PromptLevel::Critical => (IconName::Error, ui.error),
        };
        let (left, right) = dialog.display_order();
        let buttons = |indices: Vec<usize>, this: &Self, cx: &mut Context<Self>| {
            indices
                .into_iter()
                .map(|index| {
                    this.render_button(index, &dialog.buttons[index], selected == Some(index), cx)
                        .into_any_element()
                })
                .collect::<Vec<_>>()
        };
        let left = buttons(left, self, cx);
        let right = buttons(right, self, cx);
        let details = dialog
            .details
            .as_ref()
            .map(|details| self.render_details(details, ui, cx));
        let points = (!dialog.points.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .pb_1()
                .children(dialog.points.iter().map(|point| {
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
                }))
        });
        let dont_ask = dialog.dont_ask_again.then(|| {
            div()
                .id("dialog-dont-ask")
                .mt_4()
                .flex()
                .items_center()
                .gap_1p5()
                .cursor_pointer()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .hover(move |style| style.text_color(ui.foreground))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.dont_ask_again = !this.dont_ask_again;
                    cx.notify();
                }))
                .child(ui::checkbox(
                    "dialog-dont-ask-box",
                    CheckState::from_bool(dont_ask_again),
                    ui,
                ))
                .child(tr("Don’t ask again"))
        });
        let width = if dialog.details.is_some() {
            WIDE
        } else {
            WIDTH
        };
        ui::popover(ui)
            .w(px(width))
            .max_w(gpui::relative(0.9))
            .p_5()
            .flex()
            .flex_col()
            // Clicks on the dialog stay on it.
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        div()
                            .flex_none()
                            .pt(px(1.))
                            .child(icon(glyph, color).size(px(20.))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_LG))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(dialog.title.clone()),
                            )
                            .children(dialog.message.clone().map(|message| {
                                div().text_color(ui.text_muted).children(
                                    message
                                        .split("\n\n")
                                        .map(|paragraph| div().pb_1().child(paragraph.to_string()))
                                        .collect::<Vec<_>>(),
                                )
                            }))
                            .children(points)
                            .children(details)
                            .children(dont_ask),
                    ),
            )
            .child(
                div()
                    .mt_5()
                    .flex()
                    .items_center()
                    .gap_2()
                    .children(left)
                    .child(div().flex_1())
                    .children(right),
            )
    }

    /// A card in its place: under the title bar, in the middle of the window. Cards are placed
    /// alone, so one leaving and the next coming overlap.
    fn place(card: impl IntoElement) -> gpui::Div {
        div()
            .absolute()
            .top(px(TOP))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(card)
    }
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
            .font_family(theme::UI_FONT)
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
            let card = self.render_card(&dialog, self.selected, self.dont_ask_again, cx);
            root = root.child(Self::place(
                motion::Appear::dialog().apply(("dialog", key), card),
            ));
        }
        root
    }
}
