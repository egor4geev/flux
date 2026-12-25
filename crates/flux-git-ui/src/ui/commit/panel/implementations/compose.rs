//! The bottom of the Commit tab: the message with the agent's help and the history, what is wrong with it, amending, and
//! the two buttons.

use std::f32::consts::TAU;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, ClickEvent, Context, Focusable, MouseButton,
    MouseDownEvent, SharedString, Window, div, px,
};

use crate::CheckState;
use crate::model::commit::panel::checkable;
use crate::ui::commit::panel::{CommitAndPush, CommitChanges, CommitPanel};
use flux_base::actions::OpenSettings;
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion;
use flux_base::theme::Theme;

/// Height of the message's text, and the least of it.
const MESSAGE: f32 = 76.;
const MESSAGE_LEAST: f32 = 24.;

/// A window lower than this gives the list of files a part of the message's height.
const LOW_WINDOW: f32 = 600.;

/// The row under the text: the agent and the history.
const TOOLS: f32 = 30.;

/// One breath of the agent's sign while it writes the message.
const GENERATING_PULSE: Duration = Duration::from_millis(1000);

impl CommitPanel {
    pub(in crate::ui::commit::panel) fn render_compose(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        div()
            .flex_none()
            .px(px(9.))
            .pt(px(9.))
            .pb(px(11.))
            .flex()
            .flex_col()
            .gap_2()
            .border_t_1()
            .border_color(ui.divider)
            .child(self.render_message(window, cx))
            .children(self.problem.map(|problem| {
                div()
                    .id("commit-problem")
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(ui.error)
                    .child(problem)
            }))
            .child(self.render_amend(cx))
            .child(self.render_buttons(cx))
    }

    /// The message field: its focus ring comes and goes (`ui::focus_field`); a message put into it fades in. Under the
    /// text — "Write with `<Agent>`" ("Connect an agent…" when there is none) and the history.
    fn render_message(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let focused = self.message.focus_handle(cx).is_focused(window);
        let shown = self
            .message_replaced
            .map_or(1., |since| motion::animate(since, motion::FADE, window));
        let agent = if self.can_generate(cx) {
            Some(self.render_generate_button(cx))
        } else if flux_base::agent_registry::default_enabled_factory(cx).is_none() {
            Some(self.render_connect_button(cx))
        } else {
            None
        };
        let history = ui::icon_button("commit-history", IconName::History, ui)
            .size(px(24.))
            .tooltip(ui::tooltip(tr("Commit Message History"), None))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.show_history(event.position, window, cx)
                }),
            );
        let lacks = (LOW_WINDOW - f32::from(window.viewport_size().height)).max(0.);
        let height = (MESSAGE - lacks * 0.3).max(MESSAGE_LEAST);
        let field = div()
            .flex_none()
            .flex()
            .flex_col()
            .rounded(px(10.))
            .bg(ui.input_background)
            .border_1()
            .child(
                div()
                    .h(px(height))
                    .pl_1()
                    .pt_1()
                    .when(shown < 1., |text| text.opacity(shown))
                    .child(self.message.clone()),
            )
            .child(
                div()
                    .h(px(TOOLS))
                    .pl(px(5.))
                    .pr(px(4.))
                    .pb(px(3.))
                    .flex()
                    .items_center()
                    .children(agent)
                    .child(div().flex_1())
                    .child(history),
            );
        ui::focus_field(field, "commit-message-field", focused, ui)
    }

    /// "Connect an agent…": the settings.
    fn render_connect_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        self.agent_button("commit-connect-agent", ui.text_muted, cx)
            .child(
                icon(IconName::Agents, ui.text_muted)
                    .size(px(13.))
                    .flex_none(),
            )
            .child(div().min_w_0().truncate().child(tr("Connect an agent…")))
            .on_click(|_, window, cx| {
                cx.stop_propagation();
                window.dispatch_action(Box::new(OpenSettings), cx);
            })
            .into_any_element()
    }

    fn agent_button(
        &self,
        id: &'static str,
        color: gpui::Hsla,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let ui = Theme::ui(cx);
        div()
            .id(id)
            .h(px(24.))
            .min_w_0()
            .px(px(6.))
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded(px(RADIUS_SM))
            .text_size(px(12.))
            .text_color(color)
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }

    /// "Write with `<Agent>`"; while it writes, the sign breathes and a click stops it.
    fn render_generate_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let generating = self.generating.is_some();
        let name = self.claude.factory(cx).descriptor().name.clone();
        let (glyph, label) = match generating {
            true => (IconName::Stop, tr("Stop").to_string()),
            false => (IconName::Sparkle, trf("Write with {0}", &[&name])),
        };
        let hint = trf("{0} writes the message from the checked changes", &[&name]);
        let sign = icon(glyph, ui.accent_text).size(px(13.)).flex_none();
        let pulse = self
            .generating_since
            .filter(|_| generating && motion::enabled());
        let sign = match pulse {
            None => sign.into_any_element(),
            Some(since) => div()
                .flex_none()
                .child(sign)
                .with_animation(
                    "commit-generating",
                    Animation::new(GENERATING_PULSE).repeat(),
                    move |sign, _| {
                        let phase = (since.elapsed().as_secs_f32()
                            / GENERATING_PULSE.as_secs_f32())
                        .fract();
                        sign.opacity(0.45 + 0.55 * (0.5 + 0.5 * (TAU * phase).cos()))
                    },
                )
                .into_any_element(),
        };
        self.agent_button("commit-generate", ui.accent_text, cx)
            .tooltip(ui::tooltip(hint, None))
            .child(sign)
            .child(div().min_w_0().truncate().child(SharedString::from(label)))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.generate_message(cx)
            }))
            .into_any_element()
    }

    /// "Amend"; while a merge is in progress it is off and says why.
    fn render_amend(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let merging = !self.merging_repos(cx).is_empty();
        div()
            .id("commit-amend")
            .flex()
            .items_center()
            .gap(px(7.))
            .cursor_pointer()
            .text_size(px(12.5))
            .text_color(ui.text_soft)
            .hover(move |style| style.text_color(ui.foreground))
            .when(merging, |amend| {
                amend.opacity(0.5).tooltip(ui::tooltip(
                    tr("A merge is in progress: commit it instead of amending"),
                    None,
                ))
            })
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_amend(cx)))
            .child(ui::checkbox(
                "commit-amend-check",
                CheckState::from_bool(self.amend),
                ui,
            ))
            .child(tr("Amend last"))
    }

    /// "Commit 3" and "Commit and Push…": they share the width.
    fn render_buttons(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let merging = !self.merging_repos(cx).is_empty();
        // A merge whose result is HEAD's tree has no changes, and still needs its commit.
        let can_commit = !self.committing && (!self.changes.is_empty() || merging || self.amend);
        let checked = {
            let git = self.git.read(cx);
            self.changes
                .iter()
                .filter(|change| checkable(change))
                .filter(|change| git.check_state(change) != CheckState::Unchecked)
                .count()
        };
        let label = if self.amend {
            tr("Amend")
        } else {
            tr("Commit")
        };
        let label = match checked {
            0 => label.to_string(),
            count => format!("{label} {count}"),
        };
        let commit_keys = ui::shortcut_for(&CommitChanges, cx);
        let push_keys = ui::shortcut_for(&CommitAndPush, cx);
        let commit = match self.committing {
            true => ui::busy_button("commit-button", Some(tr("Committing…").into()), true, ui)
                .into_any_element(),
            false => ui::primary_button("commit-button", label, can_commit, ui)
                .min_w(px(84.))
                .justify_center()
                .tooltip(ui::tooltip(tr("Commit"), commit_keys))
                .when(can_commit, |button| {
                    button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.commit(false, window, cx)
                    }))
                })
                .into_any_element(),
        };
        let push = ui::text_button("commit-push-button", tr("Commit and Push…"), false, ui)
            .flex_1()
            .justify_center();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(7.))
            .child(commit)
            .child(
                ui::available(push, can_commit)
                    .tooltip(ui::tooltip(tr("Commit and Push…"), push_keys))
                    .when(can_commit, |button| {
                        button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.commit(true, window, cx)
                        }))
                    }),
            )
            .into_any_element()
    }
}
