use gpui::prelude::*;
use gpui::{Action, AnyElement, ClickEvent, Context, SharedString, div, px};

use crate::api::AgentConsoleEvent;
use crate::ui::console::{AgentConsole, install_option, spinner_dot};
use crate::{self as agents, CliState};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, Theme, UiColors};

/// The onboarding column's width at most.
const ONBOARDING_WIDTH: f32 = 300.;

impl AgentConsole {
    /// No sessions at all: the first one to start; while they are read — their places.
    pub(in crate::ui::console) fn render_no_sessions(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        if self.store.read(cx).saved_sessions().is_none() {
            return div()
                .px(px(10.))
                .py(px(12.))
                .flex()
                .flex_col()
                .gap(px(16.))
                .children([150., 190., 120.].map(|width| ui::skeleton(width, ui)))
                .into_any_element();
        }
        ui::empty_state(
            IconName::Chat,
            tr("No sessions"),
            tr("Start the first one — it appears here."),
            ui,
        )
        .px_2()
        .child(
            ui::text_button("claude-console-start", "", false, ui)
                .mt_1()
                .gap_1p5()
                .child(icon(IconName::Plus, ui.text_muted).size(px(14.)))
                .child(tr("New chat"))
                .on_click(
                    cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(AgentConsoleEvent::NewSession)),
                ),
        )
        .into_any_element()
    }

    /// The search or the filter of agents leaves nothing.
    pub(in crate::ui::console) fn render_nothing_found(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        ui::empty_state(IconName::Search, tr("Nothing found"), "", ui)
            .px_2()
            .child(
                ui::text_button("claude-console-show-all", tr("Show All"), false, ui)
                    .mt_1()
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.agent_filter = None;
                        this.close_search(window, cx)
                    })),
            )
            .into_any_element()
    }

    /// While no agent is ready: what to do about it.
    pub(in crate::ui::console) fn render_onboarding(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let store = self.store.read(cx);
        let desc = store.factory().descriptor();
        let content = match store.cli() {
            CliState::Checking => state(IconName::Agents, "", tr("Looking for coding agents…"), ui)
                .child(spinner_dot(ui)),
            CliState::Missing => state(
                IconName::Agents,
                tr("No agents connected"),
                tr("Connect Claude Code, ChatGPT or Gemini — Flux finds them itself."),
                ui,
            )
            .child(settings_button(false, ui))
            .child(check_again(false, ui))
            .child(
                div().w_full().mt_2().flex().flex_col().gap_2().children(
                    agents::INSTALL_COMMANDS
                        .iter()
                        .enumerate()
                        .map(|(index, (title, command))| {
                            install_option(index, tr(title), command, ui)
                        }),
                ),
            ),
            CliState::SignedOut { .. } => state(
                flux_base::icons::agent_icon_name(&desc.icon),
                trf("Sign in to {0}", &[&desc.name]),
                trf(
                    "{0} is installed, but sign-in is required. Signing in opens the browser.",
                    &[&desc.full_name],
                ),
                ui,
            )
            .child(
                ui::primary_button("claude-sign-in", tr("Sign In"), true, ui)
                    .on_click(dispatch(agents::SignIn)),
            )
            .child(settings_button(true, ui)),
            CliState::Failed(error) => state(
                IconName::Warning,
                trf("{0} doesn't respond", &[&desc.full_name]),
                "",
                ui,
            )
            .child(error_text(error.clone(), ui))
            .child(check_again(true, ui))
            .child(settings_button(true, ui)),
            CliState::NoGitBash => state(
                IconName::Warning,
                tr("Claude Code needs Git for Windows"),
                agents::git_bash_note(),
                ui,
            )
            .child(check_again(true, ui)),
            // Ready: the list draws instead.
            CliState::Ready { .. } => div(),
        };
        div()
            .id("claude-onboarding")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .child(content.w_full().max_w(px(ONBOARDING_WIDTH)).px(px(12.)))
            .into_any_element()
    }
}

fn state(
    glyph: IconName,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    ui: UiColors,
) -> gpui::Div {
    ui::empty_state(glyph, title, detail, ui)
}

fn dispatch(action: impl Action) -> impl Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App) {
    move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx)
}

fn check_again(first: bool, ui: UiColors) -> gpui::Stateful<gpui::Div> {
    choice("claude-check-again", tr("Check Again"), !first, ui)
        .on_click(dispatch(agents::CheckAgain))
}

fn settings_button(second: bool, ui: UiColors) -> gpui::Stateful<gpui::Div> {
    choice("claude-open-settings", tr("Agents Settings…"), second, ui)
        .on_click(dispatch(agents::OpenSettings))
}

/// One of the things to do; the `quiet` one goes without a box.
fn choice(
    id: &'static str,
    label: &'static str,
    quiet: bool,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    let button = ui::text_button(id, label, false, ui).mt_1();
    match quiet {
        true => button
            .border_color(gpui::transparent_black())
            .bg(gpui::transparent_black()),
        false => button,
    }
}

/// What the agent's CLI said, as it said it.
fn error_text(error: impl Into<SharedString>, ui: UiColors) -> gpui::Div {
    div()
        .w_full()
        .p_2()
        .rounded(px(RADIUS_SM))
        .bg(ui.input_background)
        .border_1()
        .border_color(ui.input_border)
        .text_left()
        .font_family(theme::code_font())
        .text_size(px(theme::TEXT_XS))
        .text_color(ui.text_muted)
        .child(error.into())
}
