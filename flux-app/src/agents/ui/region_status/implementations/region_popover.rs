use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, FontWeight, Render, Window,
    div, px,
};

use crate::agents as claude;
use crate::agents::ui::region_status::{CONTEXT, Dismiss, RegionPopover, checked, flag};
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::region_guard::{self, CheckCountry, Verdict};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf};

/// "Checked 5 s ago" counts on while the popover is open.
const TICK: Duration = Duration::from_secs(1);

impl EventEmitter<DismissEvent> for RegionPopover {}

impl Focusable for RegionPopover {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl RegionPopover {
    pub(in crate::agents::ui::region_status) fn new(
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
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
