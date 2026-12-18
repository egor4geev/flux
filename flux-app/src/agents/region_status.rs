//! The country check in sight (part «Флаг страны», wiki ADR-041): the flag in the status bar and
//! its popover, the notifications of a block and of its end. The guard itself —
//! [`crate::base::region_guard`]; the console's banner ([`crate::agents::console`]) and Settings → Claude
//! Code → Country Check ([`crate::frame::settings_view`]) use the marks and words of this module.
//!
//! The status bar's item is a pill at its right end: the flag and the country's code, muted while
//! Claude may go, red while it is blocked (a warning sign and "?" when the country can't be told),
//! a pulsing globe while Flux asks. Its tooltip says where, when it was asked and what that means
//! for Claude. A press opens the popover above it, as the language servers' item does: the big
//! flag and the country's name, the address, what it means for Claude, when it was checked, Check
//! Again (↵) and Settings… (⌘,); Esc closes. A new answer (Check Again) fades its words in, the
//! state's color glides to its new tone and the popover's height to its new text
//! (`crate::base::motion`).

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    Action, Animation, AnimationExt as _, AnyElement, App, Bounds, Context, Corner, DismissEvent,
    EventEmitter, FocusHandle, Focusable, FontWeight, Hsla, KeyBinding, MouseButton, Pixels,
    Render, Subscription, Task, Window, actions, div, point, prelude::*, px,
};

use crate::agents as claude;
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::base::region_guard::{self, CheckCountry, Refusal, RegionEvent, Verdict};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

actions!(region_popover, [Dismiss]);

const CONTEXT: &str = "RegionPopover";
const WIDTH: f32 = 320.;
/// Between the status item and the popover above it.
const ANCHOR_GAP: f32 = 6.;
/// The status item: its height and the flag's size in it.
const ITEM_HEIGHT: f32 = 20.;
const ITEM_FLAG: f32 = 14.;
/// "Checked 5 s ago" counts on while the popover is open.
const TICK: Duration = Duration::from_secs(1);
/// One breath of the pulse while Flux asks.
const PULSE: Duration = Duration::from_millis(1100);

pub fn init(cx: &mut App) {
    let popover = Some(CONTEXT);
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("escape", Dismiss, popover),
            KeyBinding::new("enter", CheckCountry, popover),
            KeyBinding::new("cmd-,", claude::OpenSettings, popover),
        ],
    );
}

// --- Words and marks ---

/// How long ago: "just now", "12 s ago", "3 min ago", "2 h ago".
pub(crate) fn ago(at: Instant) -> String {
    let seconds = at.elapsed().as_secs();
    match seconds {
        0..5 => tr("just now").to_string(),
        5..60 => trf("{0} s ago", &[&seconds]),
        60..3600 => trf("{0} min ago", &[&(seconds / 60)]),
        _ => trf("{0} h ago", &[&(seconds / 3600)]),
    }
}

/// "Checked 12 s ago" — `None` before the first answer.
pub(crate) fn checked(verdict: &Verdict) -> Option<String> {
    verdict
        .checked_at()
        .map(|at| trf("Checked {0}", &[&ago(at)]))
}

/// What the verdict means for the agent named `agent` ("Gemini"), in a few words.
pub(crate) fn state(verdict: &Verdict, agent: &str) -> String {
    match verdict {
        Verdict::Off => tr("The country check is off").to_string(),
        Verdict::Checking => tr("Checking the country…").to_string(),
        Verdict::Allowed(_) => trf("{0}'s requests are allowed", &[&agent]),
        Verdict::Blocked(_) | Verdict::Unknown(_) => trf("{0} is blocked", &[&agent]),
    }
}

/// "Finland (FI) · 203.0.113.7".
pub(crate) fn place(verdict: &Verdict) -> Option<String> {
    let location = verdict.location()?;
    let label = region_guard::country_label(&location.country);
    Some(match &location.ip {
        Some(ip) => format!("{label} · {ip}"),
        None => label,
    })
}

/// The tooltip of a flag: where and when it was checked.
pub(crate) fn tooltip_text(verdict: &Verdict) -> String {
    let first = match verdict {
        Verdict::Off => tr("The country check is off").to_string(),
        Verdict::Unknown(_) => tr("The country of the IP address is unknown").to_string(),
        Verdict::Checking => tr("Checking the country of the IP address…").to_string(),
        _ => place(verdict).unwrap_or_default(),
    };
    [Some(first), checked(verdict)]
        .into_iter()
        .flatten()
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The color of the verdict's words: red while Claude is blocked.
pub(crate) fn tone(verdict: &Verdict, ui: UiColors) -> Hsla {
    match verdict {
        Verdict::Blocked(_) | Verdict::Unknown(_) => ui.error,
        Verdict::Allowed(_) => ui.success,
        Verdict::Off | Verdict::Checking => ui.dim,
    }
}

/// The verdict's mark, `size` points: the country's flag, a warning sign when it couldn't be told,
/// a pulsing globe while Flux asks (`id` — the pulse's). `None` — the check is off.
pub(crate) fn mark(
    verdict: &Verdict,
    size: f32,
    id: &'static str,
    ui: UiColors,
) -> Option<AnyElement> {
    match verdict {
        Verdict::Off => None,
        Verdict::Checking => Some(pulse(id, icon(IconName::Globe, ui.dim).size(px(size)))),
        Verdict::Allowed(check) | Verdict::Blocked(check) => {
            Some(flag(&check.location.country, size))
        }
        Verdict::Unknown(_) => Some(
            icon(IconName::Warning, ui.error)
                .size(px(size))
                .into_any_element(),
        ),
    }
}

/// A country's flag as an emoji of `size` points.
pub(crate) fn flag(code: &str, size: f32) -> AnyElement {
    div()
        .flex_none()
        .text_size(px(size))
        .line_height(px(size + 2.))
        .child(region_guard::flag(code))
        .into_any_element()
}

/// Compact pill chip for the Agents console header: "🇫🇮 FI" (green tint when allowed, red when
/// blocked, neutral while checking). Returns `None` when the country check is turned off.
pub(crate) fn flag_chip(verdict: &Verdict, ui: UiColors) -> Option<AnyElement> {
    if *verdict == Verdict::Off {
        return None;
    }
    let code = match verdict {
        Verdict::Allowed(check) | Verdict::Blocked(check) => check.location.country.clone(),
        Verdict::Unknown(_) => "?".to_string(),
        Verdict::Off | Verdict::Checking => "…".to_string(),
    };
    let (bg, border, fg) = match verdict {
        Verdict::Allowed(_) => (
            UiColors::tint(ui.success, 0.14),
            UiColors::tint(ui.success, 0.28),
            ui.success,
        ),
        Verdict::Blocked(_) | Verdict::Unknown(_) => (
            UiColors::tint(ui.error, 0.16),
            UiColors::tint(ui.error, 0.34),
            ui.error,
        ),
        Verdict::Off | Verdict::Checking => (
            UiColors::tint(ui.foreground, 0.06),
            ui.island_border,
            ui.text_muted,
        ),
    };
    Some(
        div()
            .h(px(22.))
            .px(px(7.))
            .rounded(px(ui::RADIUS_SM))
            .bg(bg)
            .border_1()
            .border_color(border)
            .flex()
            .items_center()
            .gap_1()
            .text_size(px(theme::TEXT_XS))
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .hover(move |s| s.opacity(0.9))
            .children(mark(verdict, 12., "claude-console-region-pulse", ui))
            .child(code)
            .into_any_element(),
    )
}

/// Representative verdict for the status bar pill and its hover tooltip: first blocked agent,
/// otherwise first active agent, falling back to the default agent.
fn status_bar_verdict(cx: &App) -> Verdict {
    let verdicts: Vec<Verdict> = crate::base::agent_registry::enabled_factories(cx)
        .into_iter()
        .map(|f| region_guard::verdict_for(f.descriptor().id.as_str(), cx))
        .collect();
    verdicts
        .iter()
        .find(|v| v.blocks())
        .or_else(|| verdicts.iter().find(|v| **v != Verdict::Off))
        .cloned()
        .unwrap_or_else(|| region_guard::verdict(cx))
}

/// A slow pulse of `element` while it is drawn (still when motion is off).
pub(crate) fn pulse<E: IntoElement + Styled + 'static>(id: &'static str, element: E) -> AnyElement {
    if !crate::base::motion::enabled() {
        return element.into_any_element();
    }
    element
        .with_animation(id, Animation::new(PULSE).repeat(), |element, delta| {
            element.opacity(0.35 + 0.65 * (1. - (2. * delta - 1.).abs()))
        })
        .into_any_element()
}

// --- The status item ---

/// The status bar's item: the flag, country code, and how many agents are available (mockup `01`);
/// `None` when the check is off for all enabled agents.
pub fn status_item(cx: &App) -> Option<AnyElement> {
    let factories = crate::base::agent_registry::enabled_factories(cx);
    let verdicts: Vec<(String, Verdict)> = factories
        .iter()
        .map(|f| {
            let id = f.descriptor().id.as_str().to_string();
            let v = region_guard::verdict_for(&id, cx);
            (id, v)
        })
        .collect();
    if verdicts.is_empty() || verdicts.iter().all(|(_, v)| *v == Verdict::Off) {
        return None;
    }
    let verdict = status_bar_verdict(cx);
    let allowed_count = verdicts.iter().filter(|(_, v)| v.allows()).count();
    let blocked_count = verdicts.iter().filter(|(_, v)| v.blocks()).count();
    let total = verdicts.len();
    let ui = Theme::ui(cx);
    let any_blocked = blocked_count > 0;
    let color = if any_blocked {
        ui.error
    } else if allowed_count > 0 {
        ui.success
    } else {
        ui.text_muted
    };
    let code = match &verdict {
        Verdict::Allowed(check) | Verdict::Blocked(check) => check.location.country.clone(),
        Verdict::Unknown(_) => "?".to_string(),
        Verdict::Off | Verdict::Checking => "…".to_string(),
    };
    let summary = if any_blocked && allowed_count == 0 {
        tr("blocked").to_string()
    } else if any_blocked {
        trf("{0} of {1} available", &[&allowed_count, &total])
    } else if allowed_count > 0 {
        crate::i18n::trn(allowed_count, "{n} agent available", "{n} agents available")
    } else {
        tr("checking…").to_string()
    };
    let size = match verdict {
        Verdict::Allowed(_) | Verdict::Blocked(_) => ITEM_FLAG,
        _ => 13.,
    };
    let hover = if any_blocked {
        UiColors::tint(ui.error, 0.24)
    } else {
        ui.hover
    };
    let was_open = Rc::new(Cell::new(false));
    let bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
    let item = div()
        .id("region-status")
        .flex_none()
        .h(px(ITEM_HEIGHT))
        .px(px(7.))
        .flex()
        .items_center()
        .gap_1p5()
        .rounded(px(ITEM_HEIGHT / 2.))
        .when(any_blocked, |item| {
            item.bg(UiColors::tint(ui.error, 0.14))
                .font_weight(FontWeight::MEDIUM)
        })
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .tooltip(|window, cx| ui::tooltip(tooltip_text(&status_bar_verdict(cx)), None)(window, cx))
        .capture_any_mouse_down({
            let was_open = was_open.clone();
            move |_, window, cx| was_open.set(popover_open(window, cx))
        })
        .on_mouse_down(MouseButton::Left, {
            let bounds = bounds.clone();
            move |_, window, cx| {
                cx.stop_propagation();
                if !was_open.get() {
                    open_popover(bounds.get(), window, cx);
                }
            }
        })
        .children(mark(&verdict, size, "region-status-pulse", ui))
        .child(div().text_color(ui.foreground).child(code))
        .child(div().text_color(color).child(format!("· {summary}")));
    Some(
        div()
            .flex_none()
            .on_children_prepainted(move |children, _, _| bounds.set(children.first().copied()))
            .child(item)
            .into_any_element(),
    )
}

/// The window's popover is the country's.
fn popover_open(window: &Window, cx: &App) -> bool {
    window
        .root::<Workspace>()
        .flatten()
        .is_some_and(|workspace| workspace.read(cx).modal_is::<RegionPopover>())
}

/// Opens the popover above the status item (`item` — where it was drawn), its right edge at the
/// item's.
fn open_popover(item: Option<Bounds<Pixels>>, window: &mut Window, cx: &mut App) {
    let Some(workspace) = window.root::<Workspace>().flatten() else {
        return;
    };
    workspace.update(cx, |workspace, cx| {
        workspace.toggle_modal(window, cx, RegionPopover::new);
        match item {
            Some(item) => workspace.anchor_modal_at(
                point(item.right(), item.top() - px(ANCHOR_GAP)),
                Corner::BottomRight,
            ),
            None => workspace.anchor_modal(crate::base::popup::window_middle(window, WIDTH)),
        }
    });
}

// --- The popover ---

pub struct RegionPopover {
    focus_handle: FocusHandle,
    _subscription: Option<Subscription>,
    _tick: Task<()>,
}

impl EventEmitter<DismissEvent> for RegionPopover {}

impl Focusable for RegionPopover {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl RegionPopover {
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let subscription =
            region_guard::global(cx).map(|guard| cx.observe(&guard, |_, _, cx| cx.notify()));
        // An answer that only refreshes the time doesn't notify: the clock redraws it.
        let tick = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        Self {
            focus_handle: cx.focus_handle(),
            _subscription: subscription,
            _tick: tick,
        }
    }

    fn check_again(&mut self, cx: &mut Context<Self>) {
        region_guard::check_again(cx);
        cx.notify();
    }
}

impl Render for RegionPopover {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let asking = region_guard::global(cx).is_some_and(|guard| guard.read(cx).is_checking());
        let factories = crate::base::agent_registry::all_factories(cx);
        let any_blocked = factories
            .iter()
            .any(|f| region_guard::verdict_for(f.descriptor().id.as_str(), cx).blocks());
        let shield_color = if any_blocked { ui.error } else { ui.success };

        let check_label = if asking {
            tr("Checking…")
        } else {
            tr("Check")
        };
        let check_keys = ui::shortcut_in(&CheckCountry, &self.focus_handle, window, cx);
        let check_btn = div()
            .id("region-check-again")
            .h(px(26.))
            .px(px(9.))
            .rounded(px(ui::RADIUS_SM))
            .bg(if any_blocked {
                ui.accent
            } else {
                UiColors::tint(ui.foreground, 0.06)
            })
            .border_1()
            .border_color(if any_blocked {
                ui.accent
            } else {
                ui.island_border
            })
            .flex()
            .items_center()
            .gap_1()
            .cursor_pointer()
            .when(asking, |b| b.opacity(0.6))
            .hover(move |s| s.opacity(0.9))
            .text_size(px(theme::TEXT_XS + 0.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if any_blocked {
                ui.on_accent
            } else {
                ui.foreground
            })
            .tooltip(ui::tooltip(
                tr("Ask the country of the IP address again"),
                check_keys,
            ))
            .child(
                icon(
                    IconName::Refresh,
                    if any_blocked {
                        ui.on_accent
                    } else {
                        ui.text_muted
                    },
                )
                .size(px(12.)),
            )
            .child(check_label)
            .when(!asking, |button| {
                button.on_click(cx.listener(|this, _, _, cx| this.check_again(cx)))
            });

        let mut agent_cards = div().flex().flex_col().gap_2();
        let mut latest_checked: Option<String> = None;
        for factory in &factories {
            let desc = factory.descriptor();
            let id = desc.id.as_str();
            let cfg = crate::base::agent_registry::agent_settings(id, cx);
            let v = region_guard::verdict_for(id, cx);
            if latest_checked.is_none() {
                latest_checked = checked(&v);
            }
            let route_label = match &cfg.proxy {
                flux_agent::ProxyConfig::System => tr("System proxy").to_string(),
                flux_agent::ProxyConfig::Direct => tr("Direct").to_string(),
                flux_agent::ProxyConfig::Custom(url) => trf("Proxy: {0}", &[&url]),
            };
            let block_label = if !cfg.country_check {
                tr("check off").to_string()
            } else if cfg.blocked_countries.is_empty() {
                tr("no countries blocked").to_string()
            } else {
                trf("block: {0}", &[&cfg.blocked_countries.join(", ")])
            };
            let (badge_bg, badge_fg, badge_text, badge_flag) = match &v {
                Verdict::Allowed(check) => (
                    UiColors::tint(ui.success, 0.16),
                    ui.success,
                    trf("{0} · allowed", &[&check.location.country]),
                    Some(check.location.country.clone()),
                ),
                Verdict::Blocked(check) => (
                    UiColors::tint(ui.error, 0.16),
                    ui.error,
                    trf("{0} · blocked", &[&check.location.country]),
                    Some(check.location.country.clone()),
                ),
                Verdict::Unknown(_) => (
                    UiColors::tint(ui.error, 0.16),
                    ui.error,
                    tr("Unknown · blocked").to_string(),
                    None,
                ),
                Verdict::Checking => (
                    UiColors::tint(ui.foreground, 0.08),
                    ui.text_muted,
                    tr("Checking…").to_string(),
                    None,
                ),
                Verdict::Off => (
                    UiColors::tint(ui.foreground, 0.06),
                    ui.dim,
                    tr("Off").to_string(),
                    None,
                ),
            };
            agent_cards = agent_cards.child(
                div()
                    .p(px(10.))
                    .rounded(px(ui::RADIUS_MD))
                    .bg(ui.input_background)
                    .border_1()
                    .border_color(if v.blocks() {
                        UiColors::tint(ui.error, 0.35)
                    } else {
                        ui.island_border
                    })
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .child(crate::base::icons::agent_brand_icon(desc, 16., ui))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_size(px(theme::TEXT_MD))
                                            .text_color(ui.foreground)
                                            .child(desc.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .px(px(7.))
                                            .py(px(2.))
                                            .rounded(px(ui::RADIUS_SM))
                                            .bg(badge_bg)
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .text_size(px(theme::TEXT_XS))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(badge_fg)
                                            .children(badge_flag.as_deref().map(|c| flag(c, 11.)))
                                            .child(badge_text),
                                    ),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(ui.dim)
                                    .child(format!("{route_label} · {block_label}")),
                            ),
                    ),
            );
        }

        let settings_keys = ui::shortcut_in(&claude::OpenSettings, &self.focus_handle, window, cx);
        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.dim)
                    .child(latest_checked.unwrap_or_default()),
            )
            .child(
                ui::text_button("region-settings", tr("Settings…"), false, ui)
                    .tooltip(ui::tooltip(tr("Settings → Agents"), settings_keys))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(claude::OpenSettings), cx)
                    }),
            );

        crate::base::popup::panel(ui)
            .id("region-popover")
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .occlude()
            .w(px(340.))
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|this, _: &CheckCountry, _, cx| this.check_again(cx)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon(IconName::Shield, shield_color).size(px(15.)))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_MD))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ui.foreground)
                                    .child(tr("Country Check")),
                            ),
                    )
                    .child(check_btn),
            )
            .child(
                div()
                    .text_size(px(theme::TEXT_XS + 0.5))
                    .text_color(ui.text_muted)
                    .line_height(px(16.))
                    .child(tr(
                        "A shared proxy is checked once; an agent's own proxy is checked separately.",
                    )),
            )
            .child(agent_cards)
            .child(footer)
    }
}

// --- Notifications ---

/// The guard told something: a block or its end — a notification in this window.
pub fn on_event(workspace: &mut Workspace, event: &RegionEvent, cx: &mut Context<Workspace>) {
    match event {
        RegionEvent::Changed => {}
        RegionEvent::Blocked { agent_id, refusal } => {
            let name = crate::base::agent_registry::descriptor(agent_id.as_str(), cx)
                .map(|d| d.name)
                .unwrap_or_else(|| agent_id.as_str().to_string());
            // Only this agent's earlier notice goes: another blocked agent's stays.
            workspace.dismiss_notifications_where(|card| is_stop_notice_of(card, &name), cx);
            workspace.notify(stopped(&name, refusal), cx);
        }
        RegionEvent::Unblocked { agent_id } => {
            let name = crate::base::agent_registry::descriptor(agent_id.as_str(), cx)
                .map(|d| d.name)
                .unwrap_or_else(|| agent_id.as_str().to_string());
            workspace.dismiss_notifications_where(|card| is_stop_notice_of(card, &name), cx);
            let verdict = region_guard::verdict_for(agent_id.as_str(), cx);
            let title = match verdict.location() {
                Some(location) => trf(
                    "{0} is available again · {1}",
                    &[&name, &region_guard::country_label(&location.country)],
                ),
                None => trf("{0} is available again", &[&name]),
            };
            workspace.notify(
                Notification::info(title)
                    .group(NotificationGroup::Claude)
                    .transient(),
                cx,
            );
        }
    }
}

/// Whether `card` is the notice that Flux stopped the agent named `agent_name`.
fn is_stop_notice_of(card: &Notification, agent_name: &str) -> bool {
    card.offers(&[CheckCountry.name()])
        && card.title.as_ref() == trf("Flux stopped {0}", &[&agent_name])
}

/// An agent became blocked and everything of it stopped: why, Check Again and the settings.
fn stopped(agent_name: &str, refusal: &Refusal) -> Notification {
    let until = match refusal.country {
        Some(_) => trf(
            "Nothing goes to {0} until the country changes.",
            &[&agent_name],
        ),
        None => trf(
            "Nothing goes to {0} until the country is known.",
            &[&agent_name],
        ),
    };
    Notification::error(trf("Flux stopped {0}", &[&agent_name]))
        .body(format!("{} {until}", refusal.reason()))
        .action(tr("Check Again"), CheckCountry)
        .action(tr("Settings…"), claude::OpenSettings)
        .group(NotificationGroup::Claude)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_agent::region::Location;
    use region_guard::{Check, Failure};

    fn check(country: &str, ip: Option<&str>) -> Check {
        Check {
            location: Location {
                country: country.into(),
                ip: ip.map(str::to_string),
            },
            at: Instant::now(),
        }
    }

    #[test]
    fn the_tooltip_says_where_and_when() {
        // The country as the system names it ("Finland (FI)" on a Mac: `countries_have_names`).
        let country = region_guard::country_label;
        let allowed = Verdict::Allowed(check("FI", Some("203.0.113.7")));
        assert_eq!(
            tooltip_text(&allowed),
            format!("{} · 203.0.113.7\nChecked just now", country("FI"))
        );
        let blocked = Verdict::Blocked(check("RU", None));
        assert_eq!(
            tooltip_text(&blocked),
            format!("{}\nChecked just now", country("RU"))
        );
        let unknown = Verdict::Unknown(Failure {
            error: "offline".into(),
            at: Instant::now(),
        });
        assert_eq!(
            tooltip_text(&unknown),
            "The country of the IP address is unknown\nChecked just now"
        );
        assert_eq!(
            tooltip_text(&Verdict::Checking),
            "Checking the country of the IP address…"
        );
    }

    #[test]
    fn times_read_as_ago() {
        let now = Instant::now();
        assert_eq!(ago(now), "just now");
        if let Some(earlier) = now.checked_sub(Duration::from_secs(42)) {
            assert_eq!(ago(earlier), "42 s ago");
        }
        if let Some(earlier) = now.checked_sub(Duration::from_secs(185)) {
            assert_eq!(ago(earlier), "3 min ago");
        }
    }

    #[test]
    fn a_block_tells_why_and_offers_a_way_out() {
        let card = stopped(
            "Claude",
            &Refusal {
                country: Some("RU".into()),
            },
        );
        assert!(card.offers(&["region::CheckCountry"]));
        assert!(card.offers(&["claude::OpenSettings"]));
    }

    #[test]
    fn only_the_same_agents_notice_goes() {
        let refusal = Refusal {
            country: Some("RU".into()),
        };
        let claude = stopped("Claude", &refusal);
        let gemini = stopped("Gemini", &refusal);
        assert!(is_stop_notice_of(&claude, "Claude"));
        assert!(!is_stop_notice_of(&gemini, "Claude"));
        assert!(is_stop_notice_of(&gemini, "Gemini"));
        // Without Check Again it is some other notification.
        let other = Notification::error("Flux stopped Claude")
            .action(tr("Settings…"), claude::OpenSettings);
        assert!(!is_stop_notice_of(&other, "Claude"));
    }
}
