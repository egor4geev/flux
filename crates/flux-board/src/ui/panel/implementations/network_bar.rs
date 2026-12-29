use std::rc::Rc;

use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion;
use flux_base::theme::{self, UiColors};
use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, MouseButton, SharedString, Window, div, px};

use crate::AccessDecision;
use crate::api::{
    BoardNetworkAction, BoardNetworkView, NetworkGrantSummary, NetworkIssue, PendingNetworkRequest,
};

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
    let granted = !network.grants.is_empty();
    let has_issue = network.last_issue.is_some();
    let tip: SharedString = if pending {
        tr("Board requests network access").into()
    } else if granted {
        trf(
            "Board network access ({0})",
            &[&network.grants.len().to_string()],
        )
        .into()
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

/// Inline network permission panel rendered inside the board directly below its header/bar.
/// Pushes the page stage down so it never overlaps WebKit or WebView2 input.
pub(crate) fn render_network_bar(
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
    let (width, available_height) = size;
    let compact = width < 440. || available_height < 220.;
    let ultra_short = available_height < 150.;
    let has_pending = network.pending.is_some();
    let pad_x = if compact { 8. } else { 12. };
    let pad_y = if compact { 6. } else { 9. };
    let scroll_cap = if ultra_short {
        available_height.max(64.)
    } else if has_pending {
        (available_height - 58.).clamp(48., 190.)
    } else {
        (available_height * 0.6).clamp(80., 260.)
    };
    let scroll_body = render_network_scroll_body(
        scope,
        network,
        reveal_full_url,
        compact,
        ultra_short,
        pad_x,
        pad_y,
        scroll_cap,
        ui,
        on_action.clone(),
        on_toggle_reveal,
    );
    let pinned_actions = (!ultra_short)
        .then_some(network.pending.as_ref())
        .flatten()
        .map(|req| {
            div()
                .flex_none()
                .w_full()
                .px(px(pad_x))
                .pt(px(2.))
                .pb(px(pad_y))
                .child(render_pending_actions(
                    scope,
                    req.token,
                    req.allow_ready,
                    ui,
                    on_action,
                ))
        });
    let bg = if has_pending {
        ui.elevated.blend(UiColors::tint(ui.accent, 0.06))
    } else {
        ui.elevated
    };
    Some(
        div()
            .id(SharedString::from(format!("{scope}-board-network-bar")))
            .flex_shrink()
            .min_h_0()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .bg(bg)
            .border_b_1()
            .border_color(if has_pending {
                UiColors::tint(ui.accent, 0.35)
            } else {
                ui.divider
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(scroll_body)
            .children(pinned_actions)
            .into_any_element(),
    )
}

#[allow(clippy::too_many_arguments)]
fn render_network_scroll_body(
    scope: &str,
    network: &BoardNetworkView,
    reveal_full_url: bool,
    compact: bool,
    ultra_short: bool,
    pad_x: f32,
    pad_y: f32,
    scroll_cap: f32,
    ui: UiColors,
    on_action: NetworkActionCallback,
    on_toggle_reveal: RevealToggleCallback,
) -> AnyElement {
    let has_pending = network.pending.is_some();
    let mut scroll_body = div()
        .id(SharedString::from(format!("{scope}-board-network-scroll")))
        .flex_shrink()
        .w_full()
        .min_w_0()
        .min_h_0()
        .max_h(px(scroll_cap))
        .overflow_y_scroll()
        .px(px(pad_x))
        .pt(px(pad_y))
        .pb(px(if has_pending && !ultra_short {
            4.
        } else {
            pad_y
        }))
        .flex()
        .flex_col()
        .gap(px(if compact { 5. } else { 7. }));

    if let Some(pending) = &network.pending {
        scroll_body = scroll_body.child(render_pending_details(
            scope,
            pending,
            reveal_full_url,
            compact,
            ui,
            on_toggle_reveal,
        ));
        if ultra_short {
            scroll_body = scroll_body.child(render_pending_actions(
                scope,
                pending.token,
                pending.allow_ready,
                ui,
                on_action.clone(),
            ));
        }
    } else {
        scroll_body =
            scroll_body.child(render_drawer_header(scope, network, ui, on_action.clone()));
    }

    if network.in_flight && !has_pending {
        scroll_body = scroll_body.child(render_in_flight(scope, ui));
    }
    if let Some(issue) = network.last_issue
        && !has_pending
    {
        scroll_body = scroll_body.child(render_issue(issue, ui));
    }
    if !network.grants.is_empty() && network.panel_open {
        scroll_body = scroll_body.child(render_grants_section(
            scope,
            &network.grants,
            compact,
            ui,
            on_action,
        ));
    } else if !has_pending && network.grants.is_empty() && !network.in_flight {
        scroll_body = scroll_body.child(render_offline_help(ui));
    }
    scroll_body.into_any_element()
}

fn render_pending_details(
    scope: &str,
    req: &PendingNetworkRequest,
    reveal_full_url: bool,
    compact: bool,
    ui: UiColors,
    on_toggle_reveal: RevealToggleCallback,
) -> AnyElement {
    let shown_url = if reveal_full_url {
        &req.full_url
    } else {
        &req.safe_url
    };
    let wrap_width = if compact { 32 } else { 52 };

    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(if compact { 5. } else { 7. }))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .child(icon(IconName::Globe, ui.accent_text).size(px(14.)).flex_none())
                .child(
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ui.foreground)
                        .child(tr("Board requests network access")),
                )
                .child(
                    div()
                        .px(px(6.))
                        .py(px(1.))
                        .rounded(px(5.))
                        .bg(ui.hover)
                        .font_family(theme::code_font())
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.foreground)
                        .child(req.host.clone()),
                ),
        )
        .child(render_url_box(
            scope,
            shown_url,
            wrap_width,
            req.has_hidden_query,
            reveal_full_url,
            ui,
            on_toggle_reveal,
        ))
        .child(
            div()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_muted)
                .child(tr(
                    "Exact URL only, HTTPS GET without cookies. “Allow always” resets if this page changes.",
                )),
        )
        .into_any_element()
}

fn render_pending_actions(
    scope: &str,
    token: u64,
    ready: bool,
    ui: UiColors,
    on_action: NetworkActionCallback,
) -> AnyElement {
    let once_action = on_action.clone();
    let always_action = on_action.clone();
    let deny_action = on_action;
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .child(
            ui::primary_button(
                SharedString::from(format!("{scope}-net-allow-once")),
                tr("Allow once"),
                ready,
                ui,
            )
            .when(ready, |btn| {
                btn.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    once_action(
                        BoardNetworkAction::Decide {
                            token,
                            decision: AccessDecision::Once,
                        },
                        window,
                        cx,
                    );
                })
            }),
        )
        .child(
            ui::text_button(
                SharedString::from(format!("{scope}-net-allow-always")),
                tr("Allow always"),
                false,
                ui,
            )
            .when(!ready, |btn| btn.opacity(0.5))
            .when(ready, |btn| {
                btn.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    always_action(
                        BoardNetworkAction::Decide {
                            token,
                            decision: AccessDecision::Always,
                        },
                        window,
                        cx,
                    );
                })
            }),
        )
        .child(
            ui::text_button(
                SharedString::from(format!("{scope}-net-deny")),
                tr("Deny"),
                false,
                ui,
            )
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                deny_action(
                    BoardNetworkAction::Decide {
                        token,
                        decision: AccessDecision::Deny,
                    },
                    window,
                    cx,
                );
            }),
        )
        .into_any_element()
}

fn render_url_box(
    scope: &str,
    url: &str,
    chunk: usize,
    has_hidden_query: bool,
    revealed: bool,
    ui: UiColors,
    on_toggle_reveal: RevealToggleCallback,
) -> AnyElement {
    let wrapped = wrap_ascii_url(url, chunk);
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
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .w_full()
                .min_w_0()
                .font_family(theme::code_font())
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.foreground)
                .child(wrapped),
        )
        .when(has_hidden_query, |el| {
            let label = if revealed {
                tr("Hide query parameters")
            } else {
                tr("Show full URL")
            };
            el.child(
                div().flex().items_center().child(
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
        })
        .into_any_element()
}

fn render_drawer_header(
    scope: &str,
    network: &BoardNetworkView,
    ui: UiColors,
    on_action: NetworkActionCallback,
) -> AnyElement {
    let title = if network.grants.is_empty() {
        tr("Network access is off")
    } else {
        tr("Board network access")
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
                .child(
                    icon(
                        IconName::Globe,
                        if network.grants.is_empty() {
                            ui.text_muted
                        } else {
                            ui.accent_text
                        },
                    )
                    .size(px(14.))
                    .flex_none(),
                )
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
        NetworkIssue::BusyOrLimit => tr(
            "Last request was skipped: a board can send one request at a time, up to 32 per page.",
        ),
        NetworkIssue::FetchFailed => tr(
            "The approved request could not be completed (network error, redirect, non-2xx status, or response over 32 KiB).",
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
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.foreground)
                .child(text),
        )
        .into_any_element()
}

fn render_grants_section(
    scope: &str,
    grants: &[NetworkGrantSummary],
    compact: bool,
    ui: UiColors,
    on_action: NetworkActionCallback,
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
                .child(tr("Allowed for this board")),
        )
        .children(grants.iter().enumerate().map(|(index, grant)| {
            let grant_id = grant.id.clone();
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
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(theme::TEXT_XS))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(ui.foreground)
                                .child(grant.host.clone()),
                        )
                        .child(
                            div()
                                .font_family(theme::code_font())
                                .text_size(px(11.))
                                .text_color(ui.text_muted)
                                .child(wrap_ascii_url(&grant.safe_label, chunk)),
                        ),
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
                                grant_id: grant_id.clone(),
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
