use std::rc::Rc;

use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion;
use flux_base::theme::{self, UiColors};
use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, MouseButton, SharedString, Window, div, px};

use crate::AccessDecision;
use crate::api::{BoardNetworkAction, BoardNetworkView, NetworkIssue, PendingNetworkRequest};

pub(crate) type NetworkActionCallback = Rc<dyn Fn(BoardNetworkAction, &mut Window, &mut gpui::App)>;
pub(crate) type RevealToggleCallback = Rc<dyn Fn(&mut Window, &mut gpui::App)>;

/// Header button showing network state for the current non-preview board and toggling details.
pub(crate) fn render_network_button(
    scope: &str,
    network: &BoardNetworkView,
    show_label: bool,
    ui: UiColors,
    on_action: NetworkActionCallback,
) -> AnyElement {
    let pending = network.pending.is_some();
    let allowed = network.allowed_count();
    let granted = allowed > 0;
    let has_issue = network.last_issue.is_some();
    let tip: SharedString = if pending {
        tr("Board requests network access").into()
    } else if granted {
        trf("Board network access ({0})", &[&allowed.to_string()]).into()
    } else if has_issue {
        tr("Network request blocked").into()
    } else {
        tr("Board network access").into()
    };
    let color = if pending || granted {
        ui.accent_text
    } else if has_issue {
        ui.warning
    } else {
        ui.text_muted
    };
    let dot = if pending {
        Some(ui.accent)
    } else if granted {
        Some(ui.success)
    } else if has_issue {
        Some(ui.warning)
    } else {
        None
    };
    let id = SharedString::from(format!("{scope}-board-network-btn"));
    let btn = div()
        .id(id)
        .relative()
        .flex_none()
        .h(px(ui::ICON_BUTTON_SIZE))
        .when(pending && show_label, |el| {
            el.px(px(8.))
                .gap(px(5.))
                .bg(UiColors::tint(ui.accent, 0.14))
                .border_1()
                .border_color(UiColors::tint(ui.accent, 0.45))
        })
        .when(!(pending && show_label), |el| {
            el.w(px(ui::ICON_BUTTON_SIZE))
                .when(pending || network.panel_open, |el| el.bg(ui.list_selected))
        })
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(ui::RADIUS_SM))
        .cursor_pointer()
        .hover(move |s| s.bg(ui.hover))
        .active(motion::press)
        .tooltip(ui::tooltip(tip, None))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_action(BoardNetworkAction::TogglePanel, window, cx);
        })
        .child(icon(IconName::Globe, color).size(px(14.)).flex_none())
        .when(pending && show_label, |el| {
            el.child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.accent_text)
                    .whitespace_nowrap()
                    .child(tr("Network")),
            )
        })
        .when_some(dot.filter(|_| !(pending && show_label)), |el, dot_color| {
            el.child(
                div()
                    .absolute()
                    .top(px(3.))
                    .right(px(3.))
                    .size(px(6.))
                    .rounded_full()
                    .bg(dot_color),
            )
        });
    btn.into_any_element()
}

/// Painted after the native surface marker so only this board is shielded from input.
/// The absolute layer never changes the web page's viewport or scroll position.
pub(crate) fn render_network_dialog(
    scope: &str,
    network: &BoardNetworkView,
    reveal_full_url: bool,
    size: (f32, f32),
    ui: UiColors,
    on_action: NetworkActionCallback,
    on_toggle_reveal: RevealToggleCallback,
) -> Option<AnyElement> {
    if network.pending.is_none() && !network.panel_open {
        return None;
    }
    let (width, height) = size;
    let compact = width < 484.;
    let pad = if height < 280. || width < 410. {
        12.
    } else {
        18.
    };
    let mut body = div()
        .id(SharedString::from(format!("{scope}-board-network-scroll")))
        .flex_shrink()
        .min_h_0()
        .w_full()
        .min_w_0()
        .overflow_y_scroll()
        .p(px(pad))
        .flex()
        .flex_col()
        .gap(px(12.));
    let nothing_allowed = network.allowed_count() == 0;
    if let Some(req) = &network.pending {
        body = body.child(render_pending_details(
            scope,
            req,
            network.shared_sites.is_some(),
            reveal_full_url,
            width,
            ui,
            on_toggle_reveal,
        ));
    } else {
        body = body.child(render_drawer_header(scope, network, ui, on_action.clone()));
        // With allowed sites the page may load all the time: the line would come and go, and move
        // the buttons below it under the pointer.
        if network.in_flight && nothing_allowed {
            body = body.child(render_in_flight(scope, ui));
        }
        if let Some(issue) = network.last_issue {
            body = body.child(render_issue(issue, ui));
        }
        if nothing_allowed && !network.in_flight && network.last_issue.is_none() {
            body = body.child(render_offline_help(ui));
        }
    }
    if network.panel_open {
        body = body.children(render_allowed(scope, network, compact, ui, &on_action));
    }
    let actions = network
        .pending
        .as_ref()
        .map(|req| render_pending_actions(scope, req.token, req.allow_ready, width, ui, on_action));
    let scroll_actions = height < 180. || width < 284.;
    let mut dialog = ui::popover(ui)
        .id(SharedString::from(format!("{scope}-board-network-dialog")))
        .w_full()
        .max_w(px(if compact { 372. } else { 448. }))
        .max_h_full()
        .min_h_0()
        .flex()
        .flex_col();
    if scroll_actions {
        dialog = dialog.child(body.children(actions));
    } else {
        dialog = dialog.child(body).children(
            actions.map(|buttons| div().flex_none().px(px(pad)).pb(px(pad)).child(buttons)),
        );
    }
    Some(
        board_backdrop(scope, size, ui)
            .child(dialog)
            .into_any_element(),
    )
}

fn board_backdrop(
    scope: &str,
    (width, height): (f32, f32),
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(SharedString::from(format!("{scope}-board-network-bar")))
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .p(px(if width < 410. || height < 270. {
            8.
        } else {
            14.
        }))
        .bg(UiColors::tint(ui.shadow, 0.24))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
}

fn render_pending_details(
    scope: &str,
    req: &PendingNetworkRequest,
    for_every_board: bool,
    reveal_full_url: bool,
    width: f32,
    ui: UiColors,
    on_toggle_reveal: RevealToggleCallback,
) -> AnyElement {
    let url = if reveal_full_url {
        &req.full_url
    } else {
        &req.safe_url
    };
    let chunk =
        ((width.min(if width < 484. { 372. } else { 448. }) - 52.) / 7.5).clamp(10., 50.) as usize;
    let always = if for_every_board {
        "Always: any address on {0}, for every board. No cookies."
    } else {
        "Always: any address on {0}, for this board only. No cookies."
    };
    div()
        .w_full()
        .min_w_0()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(if width < 410. { 5. } else { 8. }))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .flex_none()
                        .size(px(34.))
                        .rounded_full()
                        .bg(UiColors::tint(ui.accent, 0.12))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(IconName::Globe, ui.accent_text).size(px(19.))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr("Allow network access?")),
                ),
        )
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(5.))
                .child(
                    div()
                        .font_family(theme::code_font())
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.foreground)
                        .child(wrap_ascii_url(url, chunk)),
                )
                .when(req.has_hidden_query, |el| {
                    let label = if reveal_full_url {
                        tr("Hide query parameters")
                    } else {
                        tr("Show full URL")
                    };
                    el.child(
                        div().flex().child(
                            div()
                                .id(SharedString::from(format!("{scope}-net-reveal-url")))
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.accent_text)
                                .cursor_pointer()
                                .hover(|s| s.underline())
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    on_toggle_reveal(window, cx);
                                })
                                .child(label),
                        ),
                    )
                }),
        )
        .child(
            div()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_soft)
                .child(trf(always, &[&req.host])),
        )
        .into_any_element()
}

fn render_pending_actions(
    scope: &str,
    token: u64,
    ready: bool,
    width: f32,
    ui: UiColors,
    on_action: NetworkActionCallback,
) -> AnyElement {
    let compact = width < 484.;
    let stacked = width < 284.;
    // No answer is taken until the question has been on screen for a moment, a refusal too: a click
    // meant for something else must not answer it.
    let button = |id, label, decision| {
        let id = SharedString::from(format!("{scope}-net-{id}"));
        let action = on_action.clone();
        let btn = match decision {
            AccessDecision::Once => ui::primary_button(id, label, ready, ui),
            AccessDecision::Always => {
                ui::text_button(id, label, false, ui).when(!ready, |btn| btn.opacity(0.5))
            }
            AccessDecision::Deny => {
                ui::quiet_button(id, label, ui).when(!ready, |btn| btn.opacity(0.5))
            }
        };
        btn.h(px(30.))
            .rounded(px(ui::RADIUS_SM))
            .when(compact, |btn| btn.px(px(8.)))
            .when(stacked, |btn| btn.w_full().justify_center())
            .when(ready, |btn| {
                btn.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    action(BoardNetworkAction::Decide { token, decision }, window, cx);
                })
            })
    };
    let once = button(
        "allow-once",
        if compact {
            tr("Just once")
        } else {
            tr("Allow once")
        },
        AccessDecision::Once,
    );
    let always = button(
        "allow-always",
        if compact {
            tr("Always")
        } else {
            tr("Allow always")
        },
        AccessDecision::Always,
    );
    let deny = button("deny", tr("Deny"), AccessDecision::Deny);
    let row = div().w_full().flex_none().flex().gap(px(6.));
    if stacked {
        row.flex_col().child(once).child(always).child(deny)
    } else {
        row.items_center()
            .flex_wrap()
            .child(deny)
            .child(div().flex_1())
            .child(always)
            .child(once)
    }
    .into_any_element()
}

fn render_drawer_header(
    scope: &str,
    network: &BoardNetworkView,
    ui: UiColors,
    on_action: NetworkActionCallback,
) -> AnyElement {
    let (title, color) = if network.allowed_count() == 0 {
        (tr("Network access is off"), ui.text_muted)
    } else {
        (tr("Board network access"), ui.accent_text)
    };
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(icon(IconName::Globe, color).size(px(14.)).flex_none())
                .child(
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ui.foreground)
                        .child(title),
                ),
        )
        .child(
            ui::icon_button(
                SharedString::from(format!("{scope}-net-close")),
                IconName::Close,
                ui,
            )
            .size(px(22.))
            .tooltip(ui::tooltip(tr("Close"), None))
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                on_action(BoardNetworkAction::ClosePanel, window, cx);
            }),
        )
        .into_any_element()
}

fn render_in_flight(scope: &str, ui: UiColors) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(theme::TEXT_XS))
        .text_color(ui.text_soft)
        .child(ui::pulse_dot(
            SharedString::from(format!("{scope}-net-inflight-dot")),
            6.,
            ui.accent,
        ))
        .child(tr("Loading approved request…"))
        .into_any_element()
}

fn render_issue(issue: NetworkIssue, ui: UiColors) -> AnyElement {
    let text = match issue {
        NetworkIssue::PolicyBlocked => tr(
            "Last request was blocked: boards allow only public HTTPS GET without custom headers or credentials.",
        ),
        NetworkIssue::InvalidUrl => tr(
            "Last request did not reach confirmation: use an exact public HTTPS URL without fragments or local addresses.",
        ),
        NetworkIssue::TooManyRequests => {
            tr("Last request was skipped: the board sends too many requests.")
        }
        NetworkIssue::FetchFailed => tr(
            "The approved request could not be completed: a network error, a redirect, a non-2xx status, or a response over 32 KiB.",
        ),
    };
    div()
        .w_full()
        .px(px(8.))
        .py(px(6.))
        .rounded(px(7.))
        .bg(UiColors::tint(ui.warning, 0.12))
        .border_1()
        .border_color(UiColors::tint(ui.warning, 0.35))
        .flex()
        .items_start()
        .gap(px(6.))
        .child(
            div().pt(px(1.)).child(
                icon(IconName::Warning, ui.warning)
                    .size(px(13.))
                    .flex_none(),
            ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.foreground)
                // A column gives the text its final width: right in the row it wrapped by letters.
                .child(div().w_full().min_w_0().child(text)),
        )
        .into_any_element()
}

/// What the board opens without a question: what every board may open, then its own sites.
fn render_allowed(
    scope: &str,
    network: &BoardNetworkView,
    compact: bool,
    ui: UiColors,
    on_action: &NetworkActionCallback,
) -> Vec<AnyElement> {
    // The common list may be long: under a question it would only be in the way.
    let common = network.shared_sites.as_deref();
    let common = common.filter(|_| network.pending.is_none());
    let lists = [
        (
            "every",
            tr("Allowed for every board"),
            common.unwrap_or_default(),
        ),
        ("own", tr("Allowed for this board"), &network.sites),
    ];
    let lists = lists.into_iter().filter(|(_, _, sites)| !sites.is_empty());
    lists
        .map(|(key, title, sites)| {
            let scope = format!("{scope}-{key}");
            render_sites_section(&scope, title, sites, compact, ui, on_action)
        })
        .collect()
}

fn render_sites_section(
    scope: &str,
    title: &'static str,
    sites: &[String],
    compact: bool,
    ui: UiColors,
    on_action: &NetworkActionCallback,
) -> AnyElement {
    let chunk = if compact { 28 } else { 48 };
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .text_size(px(theme::TEXT_XS))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.text_muted)
                .child(title),
        )
        .children(sites.iter().enumerate().map(|(index, site)| {
            let revoked = site.clone();
            let revoke = on_action.clone();
            div()
                .w_full()
                .min_w_0()
                .px(px(8.))
                .py(px(6.))
                .rounded(px(7.))
                .bg(ui.editor)
                .border_1()
                .border_color(ui.divider)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(theme::TEXT_SM))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ui.foreground)
                        .child(wrap_ascii_url(site, chunk)),
                )
                .child(
                    ui::text_button(
                        SharedString::from(format!("{scope}-net-revoke-{index}")),
                        tr("Revoke"),
                        true,
                        ui,
                    )
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        revoke(
                            BoardNetworkAction::Revoke {
                                site: revoked.clone(),
                            },
                            window,
                            cx,
                        );
                    }),
                )
        }))
        .into_any_element()
}

fn render_offline_help(ui: UiColors) -> AnyElement {
    div()
        .text_size(px(theme::TEXT_XS))
        .text_color(ui.text_muted)
        .child(tr(
            "When this board calls window.fluxFetch(url) or fetch(url) for a public HTTPS GET without headers, the permission prompt appears right here.",
        ))
        .into_any_element()
}

fn wrap_ascii_url(url: &str, chunk: usize) -> String {
    let chars: Vec<char> = url.chars().collect();
    if chars.len() <= chunk {
        return url.to_owned();
    }
    let mut lines = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        let remaining = chars.len() - start;
        if remaining <= chunk {
            lines.push(chars[start..].iter().collect::<String>());
            break;
        }
        let end = start + chunk;
        // Prefer breaking right before `?` or `&`, or right after `/`, to keep query keys intact.
        let min_break = start + chunk / 2;
        let split = (min_break..=end)
            .rev()
            .find_map(|i| match chars.get(i) {
                Some('?' | '&') if i > start => Some(i),
                Some('/') if i < end => Some(i + 1),
                _ => None,
            })
            .unwrap_or(end);
        lines.push(chars[start..split].iter().collect::<String>());
        start = split;
    }
    lines.join("\n")
}
