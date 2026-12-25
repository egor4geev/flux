use std::collections::BTreeSet;

use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{PollOption, PollSpec};
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, MouseButton, SharedString, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::i18n::tr;
use crate::ui::conversation::poll::{click, render_result, styled};
use crate::ui::conversation::view::{Conversation, LINE_HEIGHT, TEXT_SIZE};

/// The radio or the checkbox before an option.
const MARK: f32 = 15.;

impl Conversation {
    /// The poll `spec`, the part `part` of the message `message`.
    pub(in crate::ui::conversation) fn render_poll(
        &self,
        message: &str,
        part: usize,
        spec: &PollSpec,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = (message.to_string(), part);
        let voting = !spec.answered && !spec.closed;
        let quiz = spec.options.iter().any(|option| option.correct);
        let checked = self.polls.checked.get(&key).cloned().unwrap_or_default();
        let options = spec
            .options
            .iter()
            .enumerate()
            .map(|(index, option)| {
                if voting {
                    let on = checked.contains(&(index as u32));
                    self.render_choice(message, part, index, option, spec.multiple, on, ui, cx)
                } else {
                    render_result(index, option, quiz, ui)
                }
            })
            .collect::<Vec<_>>();
        let explained = self.polls.explained.contains(&key);
        let explanation = spec
            .explanation
            .as_ref()
            .filter(|_| spec.answered && explained)
            .map(|spans| {
                div()
                    .pl(px(9.))
                    .border_l_2()
                    .border_color(ui.warning)
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(styled(spans, false, ui))
            });
        let vote = (voting && spec.multiple && !checked.is_empty())
            .then(|| self.render_vote(message, part, ui, cx));
        let bulb = (spec.answered && spec.explanation.is_some())
            .then(|| self.render_bulb(message, part, explained, ui, cx));
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .text_size(px(TEXT_SIZE))
                    .line_height(px(LINE_HEIGHT))
                    .child(styled(&spec.question, true, ui)),
            )
            .child(
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(spec.kind.clone()),
            )
            .child(
                div()
                    .mt(px(4.))
                    .flex()
                    .flex_col()
                    .gap(px(if voting { 0. } else { 9. }))
                    .children(options),
            )
            .child(
                div()
                    .mt(px(4.))
                    .min_h(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .child(spec.footer.clone()),
                    )
                    .children(vote)
                    .children(bulb),
            )
            .children(explanation)
            .into_any_element()
    }

    /// "Vote" under a poll of several answers, once one is checked.
    fn render_vote(
        &self,
        message: &str,
        part: usize,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let message = message.to_string();
        ui::primary_button(("fg-poll-vote", part), tr("Vote"), true, ui)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                let key = (message.clone(), part);
                let Some(chosen) = this.polls.checked.remove(&key) else {
                    return;
                };
                this.relayout(&message);
                let chosen = chosen.into_iter().collect();
                this.emit(
                    UiEvent::PollVoted((message.clone(), part as u32, chosen)),
                    cx,
                );
                cx.notify();
            }))
            .into_any_element()
    }

    /// The bulb of an answered quiz: shows and hides the explanation.
    fn render_bulb(
        &self,
        message: &str,
        part: usize,
        explained: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let message = message.to_string();
        ui::toggle_button(("fg-poll-bulb", part), IconName::Bulb, explained, ui)
            .tooltip(ui::tooltip(tr("Explanation"), None))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                let key = (message.clone(), part);
                if !this.polls.explained.remove(&key) {
                    this.polls.explained.insert(key);
                }
                this.relayout(&message);
                cx.notify();
            }))
            .into_any_element()
    }

    /// An option to vote for: the radio or the checkbox, the text; a click votes or checks it.
    #[allow(clippy::too_many_arguments)]
    fn render_choice(
        &self,
        message: &str,
        part: usize,
        index: usize,
        option: &PollOption,
        multiple: bool,
        on: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let message = message.to_string();
        let mark = div()
            .flex_none()
            .size(px(MARK))
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .map(|mark| {
                if multiple {
                    mark.rounded(px(4.))
                } else {
                    mark.rounded(px(MARK / 2.))
                }
            })
            .map(|mark| {
                if on {
                    mark.bg(ui.accent)
                        .border_color(ui.accent)
                        .child(icon(IconName::Check, ui.on_accent).size(px(11.)))
                } else {
                    mark.border_color(ui.text_muted)
                }
            });
        div()
            .id(SharedString::from(format!("fg-poll-{part}-{index}")))
            .flex()
            .items_center()
            .gap(px(9.))
            .min_h(px(32.))
            .mx(px(-7.))
            .px(px(7.))
            .py(px(5.))
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .hover(|style| style.bg(ui.hover))
            .child(mark)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(TEXT_SIZE))
                    .line_height(px(LINE_HEIGHT))
                    .child(styled(&option.text, false, ui)),
            )
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                let key = (message.clone(), part);
                let checked = this.polls.checked.entry(key.clone()).or_default();
                let was_empty = checked.is_empty();
                match click(multiple, checked, index as u32) {
                    Some(chosen) => {
                        this.polls.checked.remove(&key);
                        this.emit(
                            UiEvent::PollVoted((message.clone(), part as u32, chosen)),
                            cx,
                        );
                    }
                    // Vote comes and goes with the first check and the last.
                    None => {
                        let now_empty = this.polls.checked.get(&key).is_none_or(BTreeSet::is_empty);
                        if was_empty != now_empty {
                            this.relayout(&message);
                        }
                    }
                }
                cx.notify();
            }))
            .into_any_element()
    }

    /// The message's bubble changed its height: it is laid out again.
    fn relayout(&self, message: &str) {
        if let Some(ix) = self.position(message) {
            self.remeasure(ix);
        }
    }
}
