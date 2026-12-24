//! The lines on top of the card: why the field waits, whom a message is for, what it answers.

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, SharedString, div, px};

use crate::api::ComposerEvent;
use crate::model::cards::ReplyKind;
use crate::ui::composer::{Composer, pulse_dot};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion::{self, Appear, TransitionExt};
use flux_base::region_guard;
use flux_base::settings;
use flux_base::theme::{self, UiColors};

/// A line on top of the card: its icon, its words, and what a click at its end does.
fn line(glyph: IconName, color: gpui::Hsla, text: impl Into<SharedString>) -> gpui::Div {
    div()
        .min_h(px(24.))
        .px(px(4.))
        .flex()
        .items_center()
        .gap(px(7.))
        .text_size(px(theme::TEXT_SM))
        .child(icon(glyph, color).size(px(13.)).flex_none())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(color)
                .child(text.into()),
        )
}

fn line_button(id: &'static str, ui: UiColors) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(22.))
        .px(px(6.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .rounded(px(RADIUS_SM))
        .cursor_pointer()
        .text_color(ui.accent_text)
        .hover(move |style| style.bg(ui.hover))
        .active(motion::press)
}

impl Composer {
    /// The lines on top of the card, the most important first.
    pub(in crate::ui::composer) fn render_banners(
        &self,
        agent_name: &str,
        checking: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        // One of them says what a message does now.
        let purpose = self
            .render_editing(ui, cx)
            .or_else(|| self.render_answering(agent_name, ui, cx))
            .or_else(|| self.render_shell(agent_name, ui, cx))
            .or_else(|| {
                let agent = self.agent.as_ref()?;
                let text = trf("Through Claude to the agent «{0}»", &[&agent.description]);
                Some(line(IconName::Agent, ui.accent_text, text).into_any_element())
            });
        self.render_region_banner(agent_name, checking, ui, cx)
            .into_iter()
            .chain(purpose)
            .collect()
    }

    /// A sent message is being edited (part 10.2).
    fn render_editing(&self, ui: UiColors, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.editing.as_ref()?;
        let cancel = line_button("claude-cancel-edit", ui)
            .child(ui::keys("Esc", ui))
            .child(tr("cancel"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.cancel_edit(cx)
            }));
        let words = line(IconName::Pencil, ui.accent_text, tr("Editing a message"));
        Some(words.child(cancel).into_any_element())
    }

    /// The user chose to write the answer: what the message answers.
    fn render_answering(
        &self,
        agent_name: &str,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let reply = self.reply.as_ref().filter(|reply| reply.asked)?;
        let (glyph, text) = match reply.kind {
            ReplyKind::Permission => return None,
            ReplyKind::Plan => (
                IconName::Plan,
                trf("What to change in the plan of {0}?", &[&agent_name]),
            ),
            ReplyKind::Question => (
                IconName::Question,
                trf("Your answer · {0}", &[&reply.question]),
            ),
        };
        let cancel = line_button("claude-cancel-answer", ui)
            .child(ui::keys("Esc", ui))
            .child(tr("cancel"))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                cx.emit(ComposerEvent::DropReply);
                this.focus(window, cx);
            }));
        Some(
            line(glyph, ui.accent_text, text)
                .child(cancel)
                .into_any_element(),
        )
    }

    /// Shell mode: where the command runs, and what the agent does with its output — a click
    /// changes it for this field.
    fn render_shell(
        &self,
        agent_name: &str,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.shell_mode {
            return None;
        }
        // The color and the `!` say it in a narrow card: the words would leave an ellipsis.
        let words = match self.narrow() {
            true => Default::default(),
            false => tr("A shell command — runs in the project's root"),
        };
        let (now, other) = match self.answers_commands(cx) {
            true => ("{0} answers the output", "{0} without an answer"),
            false => ("{0} only reads the output", "{0} with an answer"),
        };
        let keys = ui::shortcut_for(&crate::ui::composer::SendNow, cx).unwrap_or_default();
        let toggle = line_button("claude-shell-answer", ui)
            .tooltip(ui::tooltip(trf(other, &[&keys]), None))
            .child(trf(now, &[&agent_name]))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.shell_answer = Some(!this.answers_commands(cx));
                this.focus(window, cx);
                cx.notify();
            }));
        Some(
            line(IconName::Terminal, ui.success, words)
                .child(toggle)
                .into_any_element(),
        )
    }

    /// The agent answers what a `!` command printed: as Settings say, unless changed here.
    pub(in crate::ui::composer) fn answers_commands(&self, cx: &gpui::App) -> bool {
        self.shell_answer
            .unwrap_or_else(|| settings::claude(cx).answer_commands)
    }

    /// The `!` of shell mode: a badge in front of the command.
    pub(in crate::ui::composer) fn render_shell_badge(&self, ui: UiColors) -> Option<AnyElement> {
        let badge = div()
            .flex_none()
            .h(px(20.))
            .px(px(6.))
            .mt(px(1.))
            .flex()
            .items_center()
            .rounded(px(RADIUS_SM))
            .bg(UiColors::tint(ui.success, 0.16))
            .font_family(theme::code_font())
            .text_size(px(theme::TEXT_SM))
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(ui.success)
            .child("!");
        self.shell_mode.then(|| badge.into_any_element())
    }

    /// The banner on top of the card while the country check blocks Claude: the flag (a warning
    /// sign when the country is unknown), why, and "Check Again"; while the country is checked
    /// again after the block — that it is.
    pub(in crate::ui::composer) fn render_region_banner(
        &self,
        agent_name: &str,
        checking: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let refusal = self.region_refusal.as_ref()?;
        let tone = if checking { ui.dim } else { ui.warning };
        let lead = if checking {
            pulse_dot("claude-region-checking", ui).into_any_element()
        } else {
            match &refusal.country {
                Some(code) => div()
                    .text_size(px(14.))
                    .child(region_guard::flag(code))
                    .into_any_element(),
                None => icon(IconName::Warning, ui.warning)
                    .size(px(14.))
                    .into_any_element(),
            }
        };
        let (text, color) = if checking {
            (tr("Checking the country…").to_string(), ui.text_muted)
        } else {
            (refusal.message_for(agent_name), ui.foreground)
        };
        let check_again = (!checking).then(|| {
            div()
                .id("claude-region-check-again")
                .flex_none()
                .h(px(20.))
                .px(px(6.))
                .mr(px(-4.))
                .flex()
                .items_center()
                .rounded(px(RADIUS_SM))
                .cursor_pointer()
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(ui.accent_text)
                .hover(move |style| style.bg(ui.hover))
                .active(motion::press)
                .child(tr("Check Again"))
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    region_guard::check_again(cx);
                }))
        });
        let banner = div()
            .flex()
            .items_start()
            .gap(px(8.))
            .ml(px(-4.))
            .py(px(5.))
            .pl(px(9.))
            .pr(px(8.))
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .text_size(px(theme::TEXT_SM))
            .line_height(px(20.))
            .child(
                div()
                    .flex_none()
                    .w(px(16.))
                    .h(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(lead),
            )
            .child(div().flex_1().min_w_0().text_color(color).child(text))
            .children(check_again)
            .with_transition("claude-region-tone", tone, motion::FADE, |banner, tone| {
                banner
                    .bg(UiColors::tint(tone, 0.1))
                    .border_color(UiColors::tint(tone, 0.3))
            });
        Some(
            Appear::slide(0., 6.)
                .curve(motion::SMOOTH)
                .apply("claude-region-banner", div().child(banner)),
        )
    }
}
