//! The top of an agent's page: what it is, how it is now, and what to do about it.

use std::time::SystemTime;

use gpui::prelude::*;
use gpui::{AnyElement, ClipboardItem, Context, Div, FontWeight, SharedString, Window, div, px};

use crate::agents;
use crate::base::components::{self as ui, NoticeKind};
use crate::base::icons::{self, IconName, icon};
use crate::base::region_guard;
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::model::settings_view::Section;
use crate::frame::ui::settings_view::implementations::agent_detail::NARROW;
use crate::frame::ui::settings_view::implementations::agent_params::param_id;
use crate::frame::ui::settings_view::implementations::agent_rows::{default_tag, meta};
use crate::frame::ui::settings_view::{AgentFacts, AgentState, SettingsView};
use crate::i18n::{tr, trf};

/// The way back to all agents, and to the defaults of this one.
pub(super) fn way_back(facts: &AgentFacts, changed: bool, cx: &mut Context<SettingsView>) -> Div {
    let ui = Theme::ui(cx);
    let section = Section::Agent(facts.id().to_string().into());
    let back = div()
        .id("all-agents")
        .flex_none()
        .ml(px(-5.))
        .pl(px(3.))
        .pr(px(7.))
        .py(px(3.))
        .flex()
        .items_center()
        .gap(px(3.))
        .rounded(px(ui::RADIUS_SM))
        .cursor_pointer()
        .text_size(px(12.))
        .text_color(ui.text_muted)
        .hover(move |back| back.bg(ui.hover).text_color(ui.foreground))
        .on_click(cx.listener(|view, _, window, cx| view.select(Section::Agents, window, cx)))
        .child(icon(IconName::ChevronLeft, ui.text_muted).size(px(13.)))
        .child(tr("All Agents"));
    div()
        .w_full()
        .min_h(px(28.))
        .mb(px(8.))
        .flex()
        .items_center()
        .justify_between()
        .child(back)
        .when(changed, |line| {
            line.child(
                ui::text_button("reset-section", tr("Reset Section"), false, ui).on_click(
                    cx.listener(move |view, _, window, cx| {
                        view.ask_reset(Some(section.clone()), window, cx)
                    }),
                ),
            )
        })
}

/// The agent's mark, name and state, and the switch that turns it on.
pub(super) fn hero(facts: &AgentFacts, cx: &mut Context<SettingsView>) -> Div {
    let ui = Theme::ui(cx);
    let agent = facts.agent();
    let on = facts.config.enabled;
    let id = facts.id().to_string();
    let switched = param_id(&id, "enabled");
    let name = div()
        .flex()
        .items_center()
        .gap(px(9.))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(theme::TEXT_XL))
                .font_weight(FontWeight::SEMIBOLD)
                .child(agent.full_name.clone()),
        )
        .when(facts.main, |name| name.child(default_tag(ui)));
    let switch = div()
        .id(switched.clone())
        .flex_none()
        .cursor_pointer()
        .tooltip(ui::tooltip(
            tr("An agent that is off isn't offered in new chats and on buttons."),
            None,
        ))
        .on_click(cx.listener(move |view, _, window, cx| view.turn_agent(&id, !on, window, cx)))
        .child(ui::switch(
            SharedString::from(format!("{switched}-switch")),
            on,
            ui,
        ));
    div()
        .relative()
        .w_full()
        .flex()
        .items_center()
        .gap(px(14.))
        .child(crate::base::params::place(switched))
        .child(icons::agent_avatar_tile(agent, 46., 27., 13., ui))
        .child(div().flex_1().min_w_0().child(name).child(meta(facts, ui)))
        .child(switch)
}

/// What stops the agent and the way out of it; nothing while all is well or the agent is off.
pub(super) fn state_card(
    facts: &AgentFacts,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> Option<AnyElement> {
    let ui = Theme::ui(cx);
    if !facts.config.enabled {
        return None;
    }
    let agent = facts.agent();
    let id = facts.id().to_string();
    let retry = |label: &'static str, cx: &mut Context<SettingsView>| {
        let id = id.clone();
        ui::text_button("agent-retry", label, false, ui)
            .on_click(cx.listener(move |view, _, _, cx| view.check_agent(&id, cx)))
    };
    let card = match facts.state(SystemTime::now()) {
        AgentState::Checking | AgentState::Ready => return None,
        AgentState::Missing => install(facts, window, cx),
        AgentState::SignedOut => sign_in(facts, cx),
        AgentState::NeedsGit => told(
            NoticeKind::Warning,
            tr("Needs Git for Windows"),
            trf(
                "{0} runs its commands in Git Bash. Install Git for Windows and check again.",
                &[&agent.name],
            ),
            retry(tr("Check Again"), cx),
            ui,
        ),
        AgentState::Down(error) => {
            let what = tr("Update the program or check the path to it.");
            let text = match error.trim() {
                "" => what.to_string(),
                error => format!("{error}\n{what}"),
            };
            let title = trf("{0} doesn't respond", &[&agent.cli_label]);
            told(NoticeKind::Error, title, text, retry(tr("Retry"), cx), ui)
        }
        AgentState::Blocked => {
            let place = facts.verdict.location();
            let country = place.map(|place| region_guard::country_label(&place.country));
            told(
                NoticeKind::Error,
                trf("{0} is stopped by the country check", &[&agent.name]),
                trf(
                    "The IP address is now in {0}. Change the network, the proxy or the list of countries below.",
                    &[&country.unwrap_or_default()],
                ),
                country_again(facts, cx),
                ui,
            )
        }
        AgentState::Offline => told(
            NoticeKind::Warning,
            tr("No connection"),
            tr(
                "The country of the IP address couldn't be found out, so nothing new is sent. The last known data are shown.",
            ),
            country_again(facts, cx),
            ui,
        ),
        AgentState::Spent(until) => {
            let when = agents::resets_in(until, SystemTime::now());
            told(
                NoticeKind::Warning,
                tr("The subscription's limit is used up"),
                trf(
                    "It resets {0}. Until then you can work with another agent.",
                    &[&when],
                ),
                ui::text_button("other-agents", tr("Other Agents"), false, ui).on_click(
                    cx.listener(|view, _, window, cx| view.select(Section::Agents, window, cx)),
                ),
                ui,
            )
        }
    };
    Some(card.mt(px(18.)).into_any_element())
}

/// Asks for the country again.
pub(super) fn country_again(
    facts: &AgentFacts,
    cx: &mut Context<SettingsView>,
) -> impl IntoElement + use<> {
    let ui = Theme::ui(cx);
    let asking = facts.asking_country;
    let label = if asking {
        tr("Checking…")
    } else {
        tr("Check Again")
    };
    let button = ui::text_button("country-again", label, false, ui);
    ui::available(button, !asking).when(!asking, |button| {
        button.on_click(cx.listener(|_, _, _, cx| {
            region_guard::check_again(cx);
            cx.notify();
        }))
    })
}

/// A state in a few words, what it means and a button.
fn told(
    kind: NoticeKind,
    title: impl Into<SharedString>,
    text: impl Into<SharedString>,
    button: impl IntoElement,
    ui: UiColors,
) -> Div {
    let text = div()
        .w_full()
        .min_w_0()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title.into()))
        .child(
            div()
                .mt(px(2.))
                .text_color(ui.text_muted)
                .child(text.into()),
        );
    let notice = ui::notice(kind, "", ui).items_center();
    notice
        .child(div().w_full().min_w_0().child(text))
        .child(div().flex_none().child(button))
}

/// A card that asks for something to be done before the agent can work.
fn setup(title: String, text: String, ui: UiColors) -> Div {
    div()
        .w_full()
        .px(px(16.))
        .py(px(15.))
        .rounded(px(10.))
        .border_1()
        .border_color(UiColors::tint(ui.accent, 0.3))
        .bg(UiColors::tint(ui.accent, 0.06))
        .child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .mt(px(5.))
                .mb(px(10.))
                .text_color(ui.text_soft)
                .child(text),
        )
}

fn sign_in(facts: &AgentFacts, cx: &mut Context<SettingsView>) -> Div {
    let ui = Theme::ui(cx);
    let name = &facts.agent().name;
    let command = facts.login.clone();
    let text = match &command {
        Some(_) => tr(
            "Flux types the sign-in command into the terminal and waits until you are signed in.",
        ),
        None => tr("Sign in with its own program, then check it here."),
    };
    let id = facts.id().to_string();
    let button = command.map(|command| {
        ui::primary_button("agent-sign-in", tr("Sign In"), true, ui).on_click(cx.listener(
            move |view, _, window, cx| view.type_for_agent(&id, command.clone(), window, cx),
        ))
    });
    setup(trf("Sign in to {0}", &[name]), text.to_string(), ui).child(div().flex().children(button))
}

/// The commands that install the agent's program, each to copy or to run.
fn install(facts: &AgentFacts, window: &mut Window, cx: &mut Context<SettingsView>) -> Div {
    let ui = Theme::ui(cx);
    let agent = facts.agent();
    let id = facts.id().to_string();
    let commands: Vec<Div> = agent
        .install_commands
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let key = SharedString::from(format!("install-{id}-{index}"));
            let copied = window.use_keyed_state(key.clone(), cx, |_, _| ui::Copied::default());
            let copy = {
                let (copied, command) = (copied.clone(), option.command.clone());
                ui::copy_button(
                    SharedString::from(format!("{key}-copy")),
                    copied.clone().read(cx),
                    ui,
                )
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(command.clone()));
                    copied.update(cx, |copied, cx| copied.now(cx));
                })
            };
            let (id, command) = (id.clone(), option.command.clone());
            let run = ui::text_button(
                SharedString::from(format!("{key}-run")),
                tr("Install"),
                false,
                ui,
            )
            .on_click(cx.listener(move |view, _, window, cx| {
                view.type_for_agent(&id, command.clone(), window, cx)
            }));
            command_line(tr(&option.label).to_string(), &option.command, window, ui)
                .child(copy)
                .child(run)
        })
        .collect();
    setup(
        trf("Install {0}", &[&agent.cli_label]),
        tr("The command opens in the project's terminal. Flux checks the agent itself after that.")
            .to_string(),
        ui,
    )
    .children(commands)
}

/// In a narrow window the name stands above the command.
fn command_line(name: String, command: &str, window: &Window, ui: UiColors) -> Div {
    let narrow = window.viewport_size().width < px(NARROW);
    div()
        .w_full()
        .py(px(5.))
        .flex()
        .when(narrow, |line| line.flex_wrap())
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .flex_none()
                .map(|name| {
                    if narrow {
                        name.w_full()
                    } else {
                        name.w(px(150.))
                    }
                })
                .truncate()
                .text_color(ui.text_muted)
                .child(name),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .px(px(9.))
                .py(px(5.))
                .rounded(px(ui::RADIUS_SM))
                .bg(ui.input_background)
                .border_1()
                .border_color(ui.input_border)
                .font_family(theme::code_font())
                .text_size(px(12.))
                .truncate()
                .child(command.to_string()),
        )
}
