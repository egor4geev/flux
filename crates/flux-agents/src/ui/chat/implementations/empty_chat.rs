use std::time::Instant;

use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, Context, SharedString, Window, div, px};

use crate::model::composer::mode_label;
use crate::ui::chat::AgentChat;
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::landscape::{Surface, landscape};
use flux_base::motion;
use flux_base::region_guard::{self, Verdict};
use flux_base::theme::{self, Theme, UiColors};

/// The round place of the agent's sign over the greeting.
const SIGN_SIZE: f32 = 44.;

/// The first messages the greeting offers; a click writes one into the field.
const SUGGESTIONS: [&str; 3] = [
    "Study the project's structure",
    "Make a plan for a task",
    "Check my uncommitted changes",
];

/// The landscape behind a chat with nothing in it yet; once the first message is accepted it fades
/// away and isn't drawn again.
pub(in crate::ui::chat) fn scenery(
    empty: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    // Whether the picture was there, and since when it is leaving.
    let state = window.use_keyed_state("new-chat-scenery", cx, |_, _| (false, None::<Instant>));
    let (shown, mut leaving) = *state.read(cx);
    if empty {
        leaving = None;
    } else if shown {
        leaving = motion::enabled().then(Instant::now);
    }
    let gone = leaving.map_or(1., |since| motion::animate(since, motion::SMOOTH, window));
    if gone >= 1. {
        leaving = None;
    }
    if (empty, leaving) != (shown, state.read(cx).1) {
        // Not a change to redraw for: it only remembers this frame.
        state.update(cx, |state, _| *state = (empty, leaving));
    }
    if empty {
        return landscape(Surface::NewChat, window, cx);
    }
    leaving?;
    let picture = landscape(Surface::NewChat, window, cx)?;
    Some(
        div()
            .absolute()
            .inset_0()
            .opacity(1. - gone)
            .child(picture)
            .into_any_element(),
    )
}

/// The conversation in its place, over the picture while there is one.
pub(in crate::ui::chat) fn over_scenery(
    scenery: Option<AnyElement>,
    conversation: AnyElement,
) -> gpui::Div {
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        .children(scenery)
        .child(conversation)
}

/// The conversation is being read.
pub(in crate::ui::chat) fn render_loading(ui: UiColors) -> AnyElement {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.dim)
        .child(tr("Loading…"))
        .into_any_element()
}

impl AgentChat {
    /// A chat that hasn't begun: whose it is, where it works and what to begin with. The agent is
    /// chosen in the message field; the refusal of the country check stands there too.
    pub(in crate::ui::chat) fn render_greeting(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        if crate::connected_factories(cx).is_empty() {
            return render_no_agents(ui);
        }
        let session = self.session.read(cx);
        let agent = session.descriptor().clone();
        let info = &session.model().info;
        let project = info
            .cwd
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        let mode = info
            .available_modes
            .iter()
            .any(|mode| mode.id == info.mode)
            .then(|| mode_label(&info.available_modes, &info.mode));
        let place: Vec<String> = project.into_iter().chain(mode).collect();
        let brand = flux_base::icons::agent_brand_color(&agent, ui);
        let details = self.agent_details(cx);
        draft_screen(
            div()
                .child(
                    div()
                        .id("new-chat-agent")
                        .size(px(SIGN_SIZE))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(UiColors::tint(brand, 0.12))
                        .child(flux_base::icons::agent_brand_icon(&agent, 24., ui))
                        .when(!details.is_empty(), |sign| {
                            sign.tooltip(ui::tooltip(details, None))
                        }),
                )
                .child(title(trf("New chat with {0}", &[&agent.name]), ui).mt_1())
                .when(!place.is_empty(), |column| {
                    column.child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .text_center()
                            .child(place.join(" · ")),
                    )
                })
                .child(self.render_suggestions(ui, cx)),
        )
    }

    fn render_suggestions(&self, ui: UiColors, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .mt_1()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap_2()
            .children(SUGGESTIONS.iter().enumerate().map(|(index, text)| {
                let text = tr(text);
                div()
                    .id(("new-chat-suggestion", index))
                    .px(px(11.))
                    .py(px(6.))
                    .rounded(px(RADIUS_SM))
                    .border_1()
                    .border_color(ui.divider)
                    .bg(ui.elevated)
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.foreground)
                    .cursor_pointer()
                    .hover(move |style| style.border_color(ui.accent).text_color(ui.accent_text))
                    .active(move |style| style.bg(ui.elevated.blend(ui.pressed)))
                    .child(text)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.insert(text, window, cx);
                        this.focus_composer(window, cx);
                    }))
            }))
    }

    /// What the agent can do here, a line each: over its sign.
    fn agent_details(&self, cx: &App) -> SharedString {
        let session = self.session.read(cx);
        let id = session.agent_id().as_str();
        let caps = session.capabilities();
        let mut lines = vec![session.descriptor().full_name.to_string()];
        if let Some(window) = crate::limits_for(id, cx).and_then(|limits| limits.five_hour) {
            let percent = crate::percent(window.utilization);
            lines.push(format!("{} {percent}%", tr("5h")));
        }
        if caps.mcp_tools && flux_base::settings::agents(cx).flux_tools {
            lines.push(tr("Flux tools").to_string());
        }
        if caps.images || caps.context_usage {
            lines.push(tr("Images & context").to_string());
        }
        match region_guard::verdict_for(id, cx) {
            Verdict::Allowed(check) => {
                lines.push(trf("Region {0} ✓", &[&check.location.country]));
            }
            Verdict::Blocked(check) => {
                lines.push(trf("Region {0} — blocked", &[&check.location.country]));
            }
            Verdict::Unknown(_) => lines.push(tr("Region unknown").to_string()),
            Verdict::Checking | Verdict::Off => {}
        }
        lines.join("\n").into()
    }
}

fn title(text: impl Into<SharedString>, ui: UiColors) -> gpui::Div {
    div()
        .text_size(px(theme::TEXT_XL))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(ui.foreground)
        .text_center()
        .child(text.into())
}

/// A draft with no agent connected (none turned on, installed and signed in): what to do about it
/// instead of a greeting from an agent that can't start.
fn render_no_agents(ui: UiColors) -> AnyElement {
    let button = |button: gpui::Stateful<gpui::Div>, action: Box<dyn gpui::Action>| {
        button.on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
    };
    draft_screen(
        div()
            .child(icon(IconName::Agents, ui.text_muted).size(px(28.)))
            .child(title(tr("No agents connected"), ui))
            .child(
                div()
                    .max_w(px(420.))
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .text_center()
                    .line_height(px(20.))
                    .child(tr(
                        "Connect Claude Code, ChatGPT or Gemini — Flux finds them itself.",
                    )),
            )
            .child(
                div()
                    .mt_2()
                    .flex()
                    .gap_2()
                    .child(button(
                        ui::primary_button(
                            "draft-agents-settings",
                            tr("Agents Settings…"),
                            true,
                            ui,
                        ),
                        Box::new(crate::OpenSettings),
                    ))
                    .child(button(
                        ui::text_button("draft-check-again", tr("Check Again"), false, ui),
                        Box::new(crate::CheckAgain),
                    )),
            ),
    )
}

/// The draft screen's column: centered while it fits; in a short window it scrolls from its top
/// instead of spilling over the tabs and the message field (auto margins — `justify_center` would
/// push its top out of reach).
pub(crate) fn draft_screen(column: gpui::Div) -> gpui::AnyElement {
    div()
        .id("claude-draft")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .child(
            column
                .my_auto()
                .w_full()
                .px_6()
                .py_4()
                .flex()
                .flex_col()
                .items_center()
                .gap_3(),
        )
        .into_any_element()
}
