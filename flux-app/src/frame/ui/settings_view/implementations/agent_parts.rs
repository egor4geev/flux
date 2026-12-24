//! The parts of an agent's page that aren't parameters: the account, the limits, what the agent can do.

use std::path::Path;
use std::time::SystemTime;

use flux_agent::LimitWindow;
use flux_platform::paths::tilde;
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, FontWeight, PathPromptOptions, SharedString, Window, div, px,
};
use serde_json::json;

use crate::agents::{self, CliState};
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::params::{Line, Param, ParamRow, Section as Part, card, note, place};
use crate::base::settings;
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::ui::settings_view::implementations::agent_rows::state_line;
use crate::frame::ui::settings_view::{AgentFacts, SettingsView};
use crate::i18n::{tr, trf};

/// The longest path shown whole.
const PATH_CHARS: usize = 44;

/// A limit used this much is worth a warning.
const NEARLY_SPENT: f32 = 0.8;

/// The account and the program, with what can be done about them.
pub(super) fn connection(
    facts: &AgentFacts,
    path: Option<Param>,
    cx: &mut Context<SettingsView>,
) -> Part {
    let ui = Theme::ui(cx);
    let (label, told) = if facts.signed_in() {
        let account = facts.account().map(str::to_string);
        let known = account.into_iter().chain(facts.runtime.tier.clone());
        let known: Vec<String> = known.collect();
        let told = if known.is_empty() {
            tr("Signed in").to_string()
        } else {
            known.join(" · ")
        };
        (tr("Account"), div().child(told))
    } else {
        (tr("State"), state_line(facts, ui))
    };
    let account = Line::new(label)
        .hint(told)
        .control(account_buttons(facts, cx))
        .place(format!("account-{}", facts.id()))
        .into_any_element();
    let rows = path.map(|path| {
        let control = path_control(facts, cx);
        ParamRow::new(path).own(control, false).into_any_element()
    });
    Part::new(tr("Connection")).child(card(std::iter::once(account).chain(rows), ui))
}

fn account_buttons(facts: &AgentFacts, cx: &mut Context<SettingsView>) -> Div {
    let ui = Theme::ui(cx);
    let id = facts.id().to_string();
    let checking = facts.runtime.cli == CliState::Checking;
    let check = ui::text_button("agent-check", tr("Check"), false, ui);
    let check = ui::available(check, !checking).when(!checking, |button| {
        let id = id.clone();
        button.on_click(cx.listener(move |view, _, _, cx| view.check_agent(&id, cx)))
    });
    let command = facts.login.clone().filter(|_| facts.signed_in());
    let terminal = command.map(|command| {
        let id = id.clone();
        ui::text_button("agent-terminal", tr("In Terminal"), false, ui)
            .tooltip(ui::tooltip(
                tr("Sign in to another account in the terminal"),
                None,
            ))
            .on_click(cx.listener(move |view, _, window, cx| {
                view.type_for_agent(&id, command.clone(), window, cx)
            }))
    });
    let make_default = (!facts.main && facts.config.enabled).then(|| {
        ui::text_button("agent-default", tr("Make Default"), false, ui).on_click(cx.listener(
            move |view, _, _, cx| {
                let id = id.clone();
                settings::update_agents(cx, |agents| agents.default = Some(id));
                view.claude
                    .update(cx, |store, cx| store.refresh_default_factory(cx));
                cx.notify();
            },
        ))
    });
    div()
        .flex()
        .flex_wrap()
        .gap_2()
        .child(check)
        .children(terminal)
        .children(make_default)
}

/// Which program it is and the way to another one.
fn path_control(facts: &AgentFacts, cx: &mut Context<SettingsView>) -> Div {
    let ui = Theme::ui(cx);
    let short = |path: &Path| agents::shorten(&tilde(path), PATH_CHARS);
    let (text, color) = match (&facts.config.path, &facts.found) {
        (Some(path), _) => (short(path), ui.foreground),
        (None, Some(path)) => (short(path), ui.text_muted),
        (None, None) if facts.runtime.cli == CliState::Checking => {
            (tr("Looking…").to_string(), ui.text_muted)
        }
        (None, None) => (tr("Not found").to_string(), ui.warning),
    };
    let id = facts.id().to_string();
    div()
        .min_w_0()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_family(theme::code_font())
                .text_size(px(12.))
                .text_color(color)
                .child(text),
        )
        .child(
            ui::text_button("agent-path", tr("Choose…"), false, ui).on_click(
                cx.listener(move |view, _, window, cx| view.choose_program(id.clone(), window, cx)),
            ),
        )
}

impl SettingsView {
    /// "Choose…": the agent's program from a file panel; it is asked at once.
    fn choose_program(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr("Choose").into()),
        });
        cx.spawn_in(window, async move |view, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            view.update_in(cx, |view, window, cx| {
                let Some(param) = view.agent_param(&id, "path", cx) else {
                    return;
                };
                param.set(&json!(path.to_string_lossy()), window, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// How much of the subscription is used; `None` — there is nothing to tell of an agent not signed in.
pub(super) fn limits(facts: &AgentFacts, ui: UiColors) -> Option<Part> {
    if !facts.signed_in() {
        return None;
    }
    let part = Part::new(tr("Subscription limits"));
    let place = place(format!("limits-{}", facts.id()));
    if !facts.factory.capabilities().rate_limits {
        let text = trf("{0} doesn't tell its limits.", &[&facts.agent().name]);
        return Some(part.child(note(text, ui).relative().child(place)));
    }
    let limits = facts.limits.as_ref();
    let windows = |name: Option<&str>, five_hour, seven_day| -> Option<Div> {
        let meters = [(tr("5 hours"), five_hour), (tr("Week"), seven_day)];
        let meters = meters.into_iter().enumerate();
        let meters: Vec<Div> = meters
            .filter_map(|(at, (label, window))| {
                let window: LimitWindow = window?;
                let label = match name {
                    Some(name) => format!("{name} · {label}"),
                    None => label.to_string(),
                };
                Some(meter(label, window, at > 0, ui))
            })
            .collect();
        (!meters.is_empty()).then(|| div().w_full().flex().children(meters))
    };
    let mut rows: Vec<Div> = Vec::new();
    match limits {
        // One pool is what the two windows tell; several are told one by one.
        Some(limits) if limits.groups.len() > 1 => rows.extend(
            limits
                .groups
                .iter()
                .filter_map(|group| windows(Some(&group.name), group.five_hour, group.seven_day)),
        ),
        Some(limits) => rows.extend(windows(None, limits.five_hour, limits.seven_day)),
        None => {}
    }
    if rows.is_empty() {
        let row = div().w_full().px(px(16.)).py(px(13.)).flex();
        rows.push(if facts.asking_limits {
            row.gap(px(40.))
                .child(ui::skeleton(180., ui))
                .child(ui::skeleton(180., ui))
        } else {
            row.text_color(ui.text_muted)
                .child(div().flex_1().min_w_0().child(tr(
                    "Nothing is known yet: the limits come with the first answer.",
                )))
        });
    }
    let rows = rows.into_iter().map(IntoElement::into_any_element);
    Some(part.child(card(rows, ui).relative().child(place)))
}

fn meter(label: String, window: LimitWindow, beside: bool, ui: UiColors) -> Div {
    let color = match window.utilization {
        used if used >= 1. => ui.error,
        used if used >= NEARLY_SPENT => ui.warning,
        _ => ui.accent,
    };
    let when = agents::resets_in(window.resets_at, SystemTime::now());
    div()
        .flex_1()
        .min_w_0()
        .px(px(16.))
        .pt(px(13.))
        .pb(px(12.))
        .when(beside, |meter| meter.border_l_1().border_color(ui.divider))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().flex_1().min_w_0().truncate().child(label))
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("{} %", agents::percent(window.utilization))),
                ),
        )
        .child(
            div()
                .mt(px(9.))
                .mb(px(7.))
                .child(ui::meter(window.utilization, color, ui)),
        )
        .child(
            div()
                .truncate()
                .text_size(px(11.5))
                .text_color(ui.text_muted)
                .child(trf("Resets {0}", &[&when])),
        )
}

/// The lists a new session is made of are still being asked for.
pub(super) fn loading(ui: UiColors) -> Part {
    let row = |width: f32| -> AnyElement {
        div()
            .w_full()
            .h(px(46.))
            .px(px(14.))
            .flex()
            .items_center()
            .child(ui::skeleton(width, ui))
            .into_any_element()
    };
    Part::new(tr("New sessions")).child(card([row(210.), row(240.), row(190.)], ui))
}

/// What the agent can and can't do in Flux, as it declares it.
pub(super) fn abilities(facts: &AgentFacts, narrow: bool, ui: UiColors) -> Part {
    let can = facts.factory.capabilities();
    let abilities = [
        (can.file_rollback, tr("Edits with diff, review & rollback")),
        (
            can.questions || can.plan_approval,
            tr("Multiple-choice questions & plan"),
        ),
        (can.mcp_tools, tr("Flux and plugin tools")),
        (can.history, tr("Session history & resume")),
        (
            can.images || can.context_usage,
            tr("Images & context usage"),
        ),
        (can.rate_limits, tr("Subscription limits (5 h & weekly)")),
        (
            can.edit_diff_before_accept,
            tr("Edit proposed diff before accepting"),
        ),
        (can.live_subagents, tr("Live subagent progress")),
    ];
    let row = |abilities: &[(bool, &'static str)]| {
        let items = abilities.iter().map(|(can, label)| {
            let (glyph, mark, text) = if *can {
                (IconName::Check, ui.success, ui.text_soft)
            } else {
                (IconName::Minus, ui.text_muted, ui.text_muted)
            };
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(12.5))
                .text_color(text)
                .child(icon(glyph, mark).flex_none().size(px(14.)))
                .child(div().flex_1().min_w_0().child(SharedString::from(*label)))
        });
        div().w_full().flex().gap(px(20.)).children(items)
    };
    let columns = if narrow { 1 } else { 2 };
    let rows = abilities.chunks(columns).map(row);
    Part::new(trf("What {0} can do in Flux", &[&facts.agent().name])).child(
        div()
            .w_full()
            .p(px(2.))
            .flex()
            .flex_col()
            .gap(px(9.))
            .children(rows),
    )
}
