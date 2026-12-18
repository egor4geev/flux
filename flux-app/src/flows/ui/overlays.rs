//! Floating (Islands) and flush-docked (Flat) overlays around the Automations canvas (Part 3a):
//! - Left panel `[Automations | Blocks]` with 5-hour agent quota bars and collapse-to-pill.
//! - Top-right HUD (compact quotas when menu is collapsed, flow switch, Dry Run, Stop All).
//! - Grounded bottom Pulse ("Пульт"): 2-column split on wide viewports (Runs with path highlight
//!   + Approvals / Queue & Digest), 3-tab single column on narrow/high-DPI viewports.
//! - Floating bottom dock (`-`, `100%`, `+`, `Fit`, `Pulse ▾/▴`) gliding above Pulse.
//! - Floating approval toast when Pulse is collapsed and an approval is awaiting decision.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use flux_flow::{
    ApprovalResolution, ApprovalSummary, Flow, FlowScope, NodeKind, PauseReason, RunLogEntry,
    RunStatus,
};
use gpui::{
    AnyElement, App, Context, Div, FontWeight, Hsla, IntoElement, MouseButton, MouseDownEvent,
    SharedString, div, prelude::*, px,
};

use super::editor::{
    CanvasInteraction, CatalogDrag, FlowsView, LeftTab, OverlayMetrics, PulseRightView, PulseTab,
    Redo, Undo, format_duration_ms, plugin_short_name, run_status_label,
};
use crate::agents::{self, LimitLevel};
use crate::base::components::{self as ui, RADIUS_MD, RADIUS_SM, RADIUS_XL, RADIUS_XS};
use crate::base::icons::{IconName, icon};
use crate::base::settings::UiStyle;
use crate::base::theme::{self, UiColors};
use crate::base::{keymap, motion};
use crate::flows::service::{self, digest_reason_label};
use crate::flows::summary::{localized_run_summary, pause_reason_until};
use crate::flows::templates::TemplateKind;
use crate::flows::view::ai_builder::{AiBuilderMode, builder_agent_short_name};
use crate::flows::view::catalog::CatalogItem;
use crate::i18n::{tr, trf, trn};

/// Wraps a panel with Islands floating glass styling OR Flat flush opaque styling, blocking canvas
/// pan/scroll events from leaking through the overlay.
pub(super) fn overlay_panel(style: UiStyle, ui: UiColors) -> Div {
    let base = div()
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation());
    match style {
        UiStyle::Islands => base
            .rounded(px(RADIUS_XL))
            .bg(Hsla {
                a: 0.94,
                ..ui.elevated
            })
            .border_1()
            .border_color(ui.elevated_border)
            .shadow(ui::popover_shadow(ui))
            .child(ui::sheen(ui, RADIUS_XL)),
        UiStyle::Flat => base.bg(ui.island),
    }
}

/// Compact floating pill/HUD/dock chrome over the canvas (stays slightly elevated in both styles).
pub(super) fn floating_bar(style: UiStyle, ui: UiColors) -> Div {
    let base = div()
        .occlude()
        .rounded(px(12.))
        .border_1()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation());
    match style {
        UiStyle::Islands => base
            .bg(Hsla {
                a: 0.94,
                ..ui.elevated
            })
            .border_color(ui.elevated_border)
            .shadow(ui::popover_shadow(ui)),
        UiStyle::Flat => base
            .bg(ui.elevated)
            .border_color(ui.island_border)
            .shadow(ui::island_shadow(ui)),
    }
}

impl FlowsView {
    /// Show the agent of the open builder chat even after the default changes.
    fn builder_icon(&self, ui: UiColors, cx: &App) -> AnyElement {
        let factory = self
            .visible_builder()
            .map(|chat| chat.session.read(cx).factory().clone())
            .or_else(|| crate::flows::view::ai_builder::default_builder_factory(cx));
        match factory {
            Some(factory) => crate::base::icons::agent_brand_icon(factory.descriptor(), 12., ui),
            None => icon(IconName::Sparkle, ui.accent_text)
                .size(px(12.))
                .into_any_element(),
        }
    }

    /// Renders the left floating/docked menu (`[Automations | Blocks]`) and/or its collapsed
    /// top-left pill, smoothly gliding between them on collapse/expand.
    pub(super) fn render_left_overlay(
        &self,
        selected_flow: Option<&Flow>,
        metrics: OverlayMetrics,
        style: UiStyle,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut layers = Vec::with_capacity(2);
        let left_t = metrics.left_t;

        if left_t < 0.999 {
            let pill_t = (1.0 - left_t).clamp(0.0, 1.0);
            let pill = self
                .render_collapsed_left_pill(selected_flow, metrics, style, ui, cx)
                .opacity(pill_t)
                .transform_scale(motion::lerp(0.92, 1.0, pill_t))
                .transform_origin(0.0, 0.0);
            if self.left_menu_open {
                layers.push(motion::inert(pill).into_any_element());
            } else {
                layers.push(pill.into_any_element());
            }
        }

        if left_t <= 0.001 {
            return layers;
        }

        let flat = style == UiStyle::Flat;
        let margin = metrics.margin;
        let active_tab = self.left_tab;
        let slide_x = -(metrics.left_w + margin + 12.0) * (1.0 - left_t);

        let panel = overlay_panel(style, ui)
            .absolute()
            .top(px(margin))
            .left(px(margin + slide_x))
            .bottom(px(margin))
            .w(px(metrics.left_w))
            .opacity(left_t.clamp(0.0, 1.0))
            .when(flat, |d| d.border_r_1().border_color(ui.island_border))
            .flex()
            .flex_col()
            .overflow_hidden()
            // Top segmented tabs + collapse chevron
            .child(
                div()
                    .flex_none()
                    .h(px(40.))
                    .px_2p5()
                    .border_b_1()
                    .border_color(ui.divider)
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .p(px(2.))
                            .rounded(px(7.))
                            .bg(ui.input_background)
                            .border_1()
                            .border_color(ui.input_border)
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .child(self.left_tab_button(
                                "left-tab-flows",
                                LeftTab::Flows,
                                if metrics.left_w < 248.0 {
                                    tr("Flows")
                                } else {
                                    tr("Automations")
                                },
                                active_tab == LeftTab::Flows,
                                ui,
                                cx,
                            ))
                            .child(self.left_tab_button(
                                "left-tab-blocks",
                                LeftTab::Blocks,
                                tr("Blocks"),
                                active_tab == LeftTab::Blocks,
                                ui,
                                cx,
                            )),
                    )
                    .child(
                        ui::icon_button("collapse-left-menu", IconName::ChevronLeft, ui)
                            .tooltip(ui::tooltip(tr("Collapse sidebar"), None))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.left_menu_open = false;
                                cx.notify();
                            })),
                    ),
            )
            // Scrollable body
            .child(match active_tab {
                LeftTab::Flows => self.render_flows_list_body(ui, cx).into_any_element(),
                LeftTab::Blocks => self.render_blocks_catalog_body(ui, cx).into_any_element(),
            })
            // Sticky 5-hour quota bars footer
            .child(self.render_left_quota_footer(selected_flow, ui, cx));

        if !self.left_menu_open {
            layers.push(motion::inert(panel).into_any_element());
        } else {
            layers.push(panel.into_any_element());
        }
        layers
    }

    fn left_tab_button(
        &self,
        id: &'static str,
        tab: LeftTab,
        label: &'static str,
        active: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .flex_1()
            .min_w_0()
            .h(px(24.))
            .px_1()
            .rounded(px(5.))
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_size(px(theme::TEXT_XS))
            .when(active, |d| {
                d.bg(ui.accent_soft)
                    .text_color(ui.accent_text)
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .when(!active, |d| {
                d.text_color(ui.text_muted)
                    .font_weight(FontWeight::MEDIUM)
                    .hover(move |s| s.text_color(ui.foreground))
            })
            .child(div().min_w_0().truncate().child(label))
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.left_tab != tab {
                    this.left_tab = tab;
                    cx.notify();
                }
            }))
    }

    fn render_collapsed_left_pill(
        &self,
        selected_flow: Option<&Flow>,
        metrics: OverlayMetrics,
        style: UiStyle,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let (kill_switch, enabled_count) = self
            .model(cx)
            .map(|m| {
                let s = m.read(cx).snapshot();
                (s.kill_switch, s.flows.iter().filter(|f| f.enabled).count())
            })
            .unwrap_or((false, 0));

        let flow_name = selected_flow
            .map(|f| f.name.clone())
            .unwrap_or_else(|| tr("Automations").to_string());
        let dot_color = if kill_switch {
            ui.error
        } else if selected_flow.is_some_and(|f| f.enabled) {
            ui.success
        } else {
            ui.dim
        };
        let count_text = if kill_switch {
            tr("Paused").to_string()
        } else {
            trf("{0} on", &[&enabled_count.to_string()])
        };
        let badge_color = if kill_switch { ui.error } else { ui.text_muted };
        let top = if style == UiStyle::Flat {
            10.0
        } else {
            metrics.margin
        };
        let left = if style == UiStyle::Flat {
            10.0
        } else {
            metrics.margin
        };

        let compact_hud = metrics.viewport_w < 740.0;
        let hud_reserve = if compact_hud { 188.0 } else { 380.0 };
        let max_pill_w = (metrics.viewport_w - hud_reserve - left * 2.0).clamp(116.0, 280.0);
        let show_count_badge = max_pill_w >= 175.0;

        floating_bar(style, ui)
            .id("expand-left-menu-pill")
            .absolute()
            .top(px(top))
            .left(px(left))
            .max_w(px(max_pill_w))
            .px_2p5()
            .py_1p5()
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .hover(move |s| s.border_color(ui.focus_border))
            .tooltip(ui::tooltip(tr("Expand sidebar"), None))
            .child(div().flex_none().size(px(7.)).rounded_full().bg(dot_color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.foreground)
                    .child(flow_name),
            )
            .when(show_count_badge, |row| {
                row.child(ui::badge(count_text, badge_color))
            })
            .child(icon(IconName::ChevronDown, ui.text_muted).size(px(12.)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.left_menu_open = true;
                cx.notify();
            }))
    }

    fn render_flows_list_body(&self, ui: UiColors, cx: &mut Context<Self>) -> impl IntoElement {
        let (flows, active_flow_ids, pending_approvals, paused_queue, kill_switch) = self
            .model(cx)
            .map(|m| {
                let s = m.read(cx).snapshot();
                (
                    s.flows.clone(),
                    s.active_flow_ids.clone(),
                    s.pending_approvals.clone(),
                    s.paused_queue.clone(),
                    s.kill_switch,
                )
            })
            .unwrap_or_default();

        let enabled_count = flows.iter().filter(|f| f.enabled).count();
        let total_count = flows.len();
        let selected_id = self.selected_flow.clone();

        div()
            .id("flows-sidebar-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .px_1p5()
                    .py_1()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(ui::section_label(tr("My automations"), ui))
                    .child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.dim)
                            .child(format!("{enabled_count} / {total_count}")),
                    ),
            )
            .when(flows.is_empty(), |col| {
                col.child(
                    div()
                        .px_2()
                        .py_3()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.text_muted)
                        .child(tr("No flows yet. Pick a template below to get started.")),
                )
            })
            .children(flows.into_iter().map(|flow| {
                let id = flow.id.clone();
                let is_selected = selected_id.as_ref() == Some(&id);
                let is_running = active_flow_ids.iter().any(|fid| fid == &id);
                let is_paused = paused_queue.iter().any(|q| q.flow_id == id);
                let pending = pending_approvals.iter().filter(|a| a.flow_id == id).count();
                let dot_color = if kill_switch {
                    ui.error
                } else if is_running {
                    ui.accent
                } else if is_paused {
                    ui.warning
                } else if flow.enabled {
                    ui.success
                } else {
                    ui.dim
                };
                let scope_text = match &flow.scope {
                    FlowScope::Global => tr("Global").to_string(),
                    FlowScope::Project { project_id, .. } => project_id.clone(),
                    FlowScope::ProjectGroup { group_id } => group_id.clone(),
                };
                let blocks_text = trn(flow.nodes.len(), "{n} block", "{n} blocks");
                let tags = flow_source_tags(&flow, cx);
                let enabled = flow.enabled && !kill_switch;
                let raw_enabled = flow.enabled;
                let select_id = id.clone();
                let toggle_id = id.clone();
                let menu_id = id.clone();
                let delete_id = id.clone();
                // The trash shows on the row under the mouse and on the selected one.
                let delete = ui::icon_button(
                    SharedString::from(format!("flow-delete-{}", id.0)),
                    IconName::Trash,
                    ui,
                )
                .flex_none()
                .tooltip(ui::tooltip(
                    tr("Delete flow"),
                    Some(keymap::shortcut("flows::DeleteFlow", "cmd-backspace").into()),
                ))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.request_delete_flow(delete_id.clone(), window, cx);
                }))
                .when(!is_selected, |button| {
                    button
                        .opacity(0.)
                        .group_hover("flow-row", |style| style.opacity(1.))
                });

                div()
                    .id(SharedString::from(format!("flow-row-{}", id.0)))
                    .group("flow-row")
                    .px_2p5()
                    .py_2()
                    .rounded(px(RADIUS_MD))
                    .border_1()
                    .border_color(if is_selected {
                        UiColors::tint(ui.accent, 0.38)
                    } else {
                        gpui::transparent_black()
                    })
                    .flex()
                    .flex_col()
                    .gap_1()
                    .cursor_pointer()
                    .when(is_selected, |row| row.bg(ui.list_selected))
                    .when(!is_selected, |row| row.hover(move |s| s.bg(ui.hover)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.select_flow(select_id.clone(), cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.open_list_menu(menu_id.clone(), event.position, window, cx);
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_none().size(px(7.)).rounded_full().bg(dot_color))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(theme::TEXT_SM))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ui.foreground)
                                    .child(flow.name),
                            )
                            .when(pending > 0, |row| {
                                row.child(
                                    div()
                                        .flex_none()
                                        .h(px(18.))
                                        .px_1p5()
                                        .rounded(px(9.))
                                        .bg(UiColors::tint(ui.warning, 0.16))
                                        .flex()
                                        .items_center()
                                        .gap(px(3.))
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(ui.warning)
                                        .child(icon(IconName::Shield, ui.warning).size(px(10.)))
                                        .child(pending.to_string()),
                                )
                            })
                            .child(delete)
                            .child(
                                ui::switch(
                                    SharedString::from(format!("flow-enable-{}", id.0)),
                                    enabled,
                                    ui,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        if let Some(model) = this.model(cx) {
                                            model.update(cx, |m, cx| {
                                                m.set_flow_enabled(
                                                    toggle_id.clone(),
                                                    !raw_enabled,
                                                    cx,
                                                );
                                            });
                                        }
                                    },
                                )),
                            ),
                    )
                    .child(
                        div()
                            .pl(px(15.))
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.text_muted)
                            .child(blocks_text)
                            .child("·")
                            .child(div().truncate().child(scope_text)),
                    )
                    .when(!tags.is_empty(), |card| {
                        card.child(
                            div()
                                .pl(px(15.))
                                .pt(px(2.))
                                .flex()
                                .flex_wrap()
                                .gap_1()
                                .children(
                                    tags.into_iter().map(|tag| ui::badge(tag, ui.text_muted)),
                                ),
                        )
                    })
            }))
            .child(
                div()
                    .mt_2()
                    .pt_2()
                    .border_t_1()
                    .border_color(ui.divider)
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .px_1p5()
                            .child(ui::section_label(tr("New flow from template"), ui)),
                    )
                    .child(self.template_sidebar_button(
                        "new-template-telegram",
                        TemplateKind::TelegramResponder,
                        IconName::Send,
                        ui.cyan,
                        ui,
                        cx,
                    ))
                    .child(self.template_sidebar_button(
                        "new-template-tracker",
                        TemplateKind::TrackerSummon,
                        IconName::Bell,
                        ui.amber,
                        ui,
                        cx,
                    ))
                    .child(
                        div()
                            .id("new-blank-flow")
                            .px_2p5()
                            .py_1p5()
                            .rounded(px(RADIUS_MD))
                            .border_1()
                            .border_color(ui.divider)
                            .bg(ui.input_background)
                            .flex()
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .hover(move |s| s.bg(ui.hover).border_color(ui.focus_border))
                            .child(icon(IconName::Flows, ui.text_muted).size(px(13.)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(theme::TEXT_SM))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ui.foreground)
                                    .child(tr("Blank workflow")),
                            )
                            .child(icon(IconName::Plus, ui.text_muted).size(px(12.)))
                            .on_click(cx.listener(|this, _, _, cx| this.create_blank(cx))),
                    ),
            )
    }

    fn template_sidebar_button(
        &self,
        id: &'static str,
        kind: TemplateKind,
        glyph: IconName,
        tint: Hsla,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .px_2p5()
            .py_1p5()
            .rounded(px(RADIUS_MD))
            .border_1()
            .border_color(UiColors::tint(ui.accent, 0.34))
            .bg(ui.accent_soft)
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .hover(move |s| {
                s.bg(UiColors::tint(ui.accent, 0.25))
                    .border_color(ui.accent)
            })
            .child(icon(glyph, tint).size(px(13.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.accent_text)
                    .child(kind.title()),
            )
            .child(icon(IconName::Plus, ui.accent_text).size(px(12.)))
            .on_click(cx.listener(move |this, _, _, cx| this.create_template(kind, cx)))
    }

    fn render_blocks_catalog_body(&self, ui: UiColors, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.blocks_search_input.read(cx).text().to_lowercase();
        let groups = self.catalog_groups(ui, cx);

        div()
            .id("flows-blocks-catalog")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(self.blocks_search_input.clone()),
            )
            .child(
                div()
                    .px_1()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.dim)
                    .child(tr("Drag onto canvas or click to add")),
            )
            .children(groups.into_iter().filter_map(|(group_name, items)| {
                let matched: Vec<CatalogItem> = items
                    .into_iter()
                    .filter(|b| {
                        query.is_empty()
                            || b.title.to_lowercase().contains(&query)
                            || b.subtitle.to_lowercase().contains(&query)
                            || b.source.to_lowercase().contains(&query)
                            || group_name.to_lowercase().contains(&query)
                    })
                    .collect();
                if matched.is_empty() {
                    return None;
                }
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().px_1p5().child(ui::section_label(group_name, ui)))
                        .children(matched.into_iter().map(|block| {
                            let drag_id = block.id.clone();
                            let drag_title = block.title.clone();
                            let drag_source = block.source.clone();
                            let drag_icon = block.icon;
                            let drag_color = block.color;
                            div()
                                .id(SharedString::from(format!("catalog-block-{}", block.id)))
                                .px_2()
                                .py_1p5()
                                .rounded(px(RADIUS_MD))
                                .border_1()
                                .border_color(ui.divider)
                                .bg(ui.input_background)
                                .flex()
                                .items_center()
                                .gap_2()
                                .cursor_grab()
                                .hover(move |s| s.bg(ui.hover).border_color(ui.focus_border))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                        cx.stop_propagation();
                                        window.focus(&this.focus_handle);
                                        this.interaction =
                                            Some(CanvasInteraction::CatalogDrag(CatalogDrag {
                                                item_id: drag_id.clone(),
                                                title: drag_title.clone(),
                                                source: drag_source.clone(),
                                                icon: drag_icon,
                                                color: drag_color,
                                                start_window: event.position,
                                                cursor_window: event.position,
                                                moved: false,
                                            }));
                                        cx.notify();
                                    }),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .size(px(26.))
                                        .rounded(px(7.))
                                        .bg(UiColors::tint(block.color, 0.16))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(icon(block.icon, block.color).size(px(14.))),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(theme::TEXT_SM))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(ui.foreground)
                                                .child(block.title),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(theme::TEXT_XS))
                                                .text_color(ui.dim)
                                                .child(block.subtitle),
                                        ),
                                )
                                .child(icon(IconName::Plus, ui.dim).size(px(11.)))
                        })),
                )
            }))
    }

    fn render_left_quota_footer(
        &self,
        selected_flow: Option<&Flow>,
        ui: UiColors,
        cx: &App,
    ) -> impl IntoElement {
        let factories = crate::base::agent_registry::enabled_factories(cx);
        let now = SystemTime::now();
        let reserves = selected_flow_reserves(selected_flow);

        div()
            .flex_none()
            .px_3()
            .py_2p5()
            .border_t_1()
            .border_color(ui.divider)
            .bg(UiColors::tint(ui.input_background, 0.45))
            .flex()
            .flex_col()
            .gap_1p5()
            .child(ui::section_label(tr("5-hour agent quotas"), ui))
            .when(factories.is_empty(), |col| {
                col.child(
                    div()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.text_muted)
                        .child(tr("No agents enabled in Settings.")),
                )
            })
            .children(factories.into_iter().map(|factory| {
                let desc = factory.descriptor();
                let id = desc.id.as_str();
                let limits = agents::limits_for(id, cx);
                let five_h = limits.and_then(|l| l.five_hour.as_ref());
                let pct = five_h.map(|w| agents::percent(w.utilization));
                let reserve = reserves.get(id).copied().unwrap_or(20);
                let cap = 100u8.saturating_sub(reserve);
                let brand = crate::base::icons::agent_brand_color(desc, ui);
                let fill_color = match five_h.map(|w| agents::limit_level(w.utilization)) {
                    Some(LimitLevel::Critical) => ui.error,
                    Some(LimitLevel::Warning) => ui.warning,
                    _ => brand,
                };
                let right_label = match five_h {
                    Some(w) => {
                        let used = format!("{}%", agents::percent(w.utilization));
                        let reset = agents::resets_in(w.resets_at, now);
                        if reset.is_empty() {
                            used
                        } else {
                            format!("{used} · {reset}")
                        }
                    }
                    None => tr("No data yet").to_string(),
                };
                let bar_fraction = pct.map_or(0.0, |p| (p as f32 / 100.0).clamp(0.0, 1.0));
                let cap_fraction = (cap as f32 / 100.0).clamp(0.05, 0.98);

                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .text_size(px(theme::TEXT_XS))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(brand)
                                    .child(desc.name.clone()),
                            )
                            .child(div().text_color(ui.text_muted).child(right_label)),
                    )
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h(px(5.))
                            .rounded(px(3.))
                            .bg(ui.divider)
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(bar_fraction))
                                    .rounded(px(3.))
                                    .bg(fill_color),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left(gpui::relative(cap_fraction))
                                    .w(px(2.))
                                    .bg(ui.warning),
                            ),
                    )
            }))
    }

    /// Floating top-right HUD: compact quotas (when sidebar collapsed), flow switch, Dry Run,
    /// flow settings button, and global Stop All / Resume All.
    pub(super) fn render_top_right_hud(
        &self,
        selected_flow: Option<&Flow>,
        metrics: OverlayMetrics,
        style: UiStyle,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (kill_switch, active_runs, paused_count) = self
            .model(cx)
            .map(|m| {
                let s = m.read(cx).snapshot();
                (s.kill_switch, s.active_runs, s.paused_queue.len())
            })
            .unwrap_or((false, 0, 0));

        let dry_run_busy = selected_flow.is_some_and(|f| {
            self.model(cx)
                .is_some_and(|m| m.read(cx).is_dry_run_busy(&f.id))
        });

        // Shift HUD left of flush right inspector in Flat style so headers never collide.
        let right_offset = if style == UiStyle::Flat {
            motion::lerp(10.0, metrics.inspector_w + 10.0, metrics.inspector_t)
        } else {
            metrics.margin
        };
        let top_offset = if style == UiStyle::Flat {
            10.0
        } else {
            metrics.margin
        };

        let compact_hud = metrics.viewport_w < 740.0;
        let show_compact_quotas = !self.left_menu_open && metrics.viewport_w >= 860.0;
        let show_status_badge = !compact_hud;
        let reserves = selected_flow_reserves(selected_flow);

        let status_pill = if kill_switch {
            (tr("All stopped").to_string(), ui.error)
        } else if active_runs > 0 {
            (trn(active_runs, "{n} running", "{n} running"), ui.accent)
        } else if paused_count > 0 {
            (trn(paused_count, "{n} paused", "{n} paused"), ui.warning)
        } else if selected_flow.is_some_and(|f| f.enabled) {
            (tr("Active").to_string(), ui.success)
        } else {
            (tr("Off").to_string(), ui.dim)
        };

        floating_bar(style, ui)
            .absolute()
            .top(px(top_offset))
            .right(px(right_offset))
            .when(compact_hud, |b| b.px_2().py_1().gap_1p5())
            .when(!compact_hud, |b| b.px_2p5().py_1p5().gap_2())
            .flex()
            .items_center()
            .when(show_compact_quotas, |bar| {
                let factories = crate::base::agent_registry::enabled_factories(cx);
                let max_quotas = if metrics.viewport_w >= 1060.0 { 3 } else { 2 };
                bar.children(factories.into_iter().take(max_quotas).map(|f| {
                    let desc = f.descriptor();
                    let id = desc.id.as_str();
                    let pct = agents::limits_for(id, cx)
                        .and_then(|l| l.five_hour.as_ref())
                        .map(|w| agents::percent(w.utilization));
                    let cap = 100u8.saturating_sub(reserves.get(id).copied().unwrap_or(20));
                    let name = desc.name.as_str();
                    let color = crate::base::icons::agent_brand_color(desc, ui);
                    let txt = match pct {
                        Some(p) => format!("{name} {p}% / {cap}%"),
                        None => format!("{name} — / {cap}%"),
                    };
                    ui::badge(txt, color)
                }))
                .child(div().w(px(1.)).h(px(16.)).bg(ui.divider))
            })
            .when(show_status_badge, |bar| {
                bar.child(ui::badge(status_pill.0, status_pill.1))
            })
            .children(selected_flow.map(|flow| {
                let fid = flow.id.clone();
                let raw_enabled = flow.enabled;
                let active_on = flow.enabled && !kill_switch;
                ui::switch("hud-flow-enabled", active_on, ui).on_click(cx.listener(
                    move |this, _, _, cx| {
                        if let Some(model) = this.model(cx) {
                            model.update(cx, |m, cx| {
                                m.set_flow_enabled(fid.clone(), !raw_enabled, cx)
                            });
                        }
                    },
                ))
            }))
            .when(selected_flow.is_some(), |bar| {
                bar.child(div().w(px(1.)).h(px(16.)).bg(ui.divider))
                    .child(if dry_run_busy {
                        ui::busy_button(
                            "hud-dry-run",
                            (!compact_hud).then(|| tr("Running…").into()),
                            false,
                            ui,
                        )
                        .into_any_element()
                    } else {
                        div()
                            .id("hud-dry-run")
                            .h(px(24.))
                            .when(compact_hud, |b| b.w(px(26.)).justify_center())
                            .when(!compact_hud, |b| b.px_2().gap_1p5())
                            .rounded(px(RADIUS_SM))
                            .border_1()
                            .border_color(UiColors::tint(ui.success, 0.44))
                            .bg(UiColors::tint(ui.success, 0.14))
                            .flex()
                            .items_center()
                            .text_size(px(theme::TEXT_XS))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ui.success)
                            .cursor_pointer()
                            .hover(move |s| s.bg(UiColors::tint(ui.success, 0.24)))
                            .tooltip(ui::tooltip(tr("Dry Run"), None))
                            .child(icon(IconName::Play, ui.success).size(px(11.)))
                            .when(!compact_hud, |b| b.child(tr("Dry Run")))
                            .on_click(cx.listener(|this, _, _, cx| this.trigger_dry_run(cx)))
                            .into_any_element()
                    })
                    .child(
                        ui::icon_button("hud-flow-settings", IconName::Settings, ui)
                            .tooltip(ui::tooltip(tr("Flow settings"), None))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_flow_settings(cx);
                            })),
                    )
            })
            .child(div().w(px(1.)).h(px(16.)).bg(ui.divider))
            .child(if kill_switch {
                div()
                    .id("resume-all-flows")
                    .h(px(24.))
                    .when(compact_hud, |b| b.w(px(26.)).justify_center())
                    .when(!compact_hud, |b| b.px_2().gap_1())
                    .rounded(px(RADIUS_SM))
                    .bg(ui.error)
                    .flex()
                    .items_center()
                    .text_size(px(theme::TEXT_XS))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.on_accent)
                    .cursor_pointer()
                    .hover(move |s| s.bg(UiColors::tint(ui.error, 0.85)))
                    .tooltip(ui::tooltip(tr("Resume All"), None))
                    .when(compact_hud, |b| {
                        b.child(icon(IconName::Play, ui.on_accent).size(px(11.)))
                    })
                    .when(!compact_hud, |b| b.child(tr("Resume All")))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(model) = this.model(cx) {
                            model.update(cx, |m, cx| m.set_kill_switch(false, cx));
                        }
                    }))
            } else {
                div()
                    .id("stop-all-flows")
                    .h(px(24.))
                    .when(compact_hud, |b| b.w(px(26.)).justify_center())
                    .when(!compact_hud, |b| b.px_2().gap_1p5())
                    .rounded(px(RADIUS_SM))
                    .border_1()
                    .border_color(UiColors::tint(ui.error, 0.45))
                    .bg(UiColors::tint(ui.error, 0.13))
                    .flex()
                    .items_center()
                    .text_size(px(theme::TEXT_XS))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.error)
                    .cursor_pointer()
                    .hover(move |s| s.bg(UiColors::tint(ui.error, 0.24)))
                    .tooltip(ui::tooltip(tr("Stop All"), None))
                    .child(icon(IconName::Stop, ui.error).size(px(11.)))
                    .when(!compact_hud, |b| b.child(tr("Stop All")))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(model) = this.model(cx) {
                            model.update(cx, |m, cx| m.set_kill_switch(true, cx));
                        }
                    }))
            })
    }

    /// Grounded bottom Pulse sheet ("Пульт"): 2-column split on wide viewports, 3-tab on narrow.
    pub(super) fn render_pulse_sheet(
        &self,
        has_active_trace: bool,
        metrics: OverlayMetrics,
        style: UiStyle,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let pulse_t = metrics.pulse_t;
        if pulse_t <= 0.001 {
            return None;
        }
        let (approvals, private_count, runs, queue, digest, keep_awake) = self
            .model(cx)
            .map(|m| {
                let model = m.read(cx);
                let s = model.snapshot();
                (
                    s.pending_approvals.clone(),
                    s.private_approvals.len(),
                    model.recent_runs().to_vec(),
                    s.paused_queue.clone(),
                    s.digest.clone(),
                    s.keep_awake_held,
                )
            })
            .unwrap_or_default();

        let flat = style == UiStyle::Flat;
        let left_edge = metrics.pulse_left();
        let right_edge = metrics.margin;
        let bottom_edge = metrics.margin;
        let total_approvals = approvals.len() + private_count;
        let queue_total = queue.len() + digest.len();
        let pulse_w = metrics.pulse_width();
        let split_layout = pulse_w >= 760.0;
        let tight_pulse = pulse_w < 480.0;
        let hide_pulse_title = !split_layout && pulse_w < 400.0;

        let slide_y = (metrics.pulse_h + bottom_edge + 12.0) * (1.0 - pulse_t);

        let panel = overlay_panel(style, ui)
            .absolute()
            .left(px(left_edge))
            .right(px(right_edge))
            .bottom(px(bottom_edge - slide_y))
            .h(px(metrics.pulse_h))
            .opacity(pulse_t.clamp(0.0, 1.0))
            .when(flat, |d| d.border_t_1().border_color(ui.island_border))
            .flex()
            .flex_col()
            .overflow_hidden()
            // Header
            .child(
                div()
                    .flex_none()
                    .h(px(36.))
                    .when(tight_pulse, |d| d.px_2().gap_1())
                    .when(!tight_pulse, |d| d.px_3().gap_2())
                    .border_b_1()
                    .border_color(ui.divider)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .when(tight_pulse, |r| r.gap_1())
                            .when(!tight_pulse, |r| r.gap_2())
                            .child(div().flex_none().size(px(7.)).rounded_full().bg(ui.success))
                            .when(!hide_pulse_title, |row| {
                                row.child(
                                    div()
                                        .flex_none()
                                        .text_size(px(theme::TEXT_SM))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(ui.foreground)
                                        .child(tr("Pulse")),
                                )
                            })
                            .when(!split_layout, |row| {
                                row.child(self.pulse_tab_button(
                                    "pulse-tab-approvals",
                                    PulseTab::Approvals,
                                    tr("Approvals"),
                                    total_approvals,
                                    ui.warning,
                                    tight_pulse,
                                    ui,
                                    cx,
                                ))
                                .child(self.pulse_tab_button(
                                    "pulse-tab-runs",
                                    PulseTab::Runs,
                                    tr("Runs"),
                                    runs.len(),
                                    ui.accent,
                                    tight_pulse,
                                    ui,
                                    cx,
                                ))
                                .child(self.pulse_tab_button(
                                    "pulse-tab-queue",
                                    PulseTab::Queue,
                                    if tight_pulse {
                                        tr("Queue")
                                    } else {
                                        tr("Queue & Digest")
                                    },
                                    queue_total,
                                    ui.info,
                                    tight_pulse,
                                    ui,
                                    cx,
                                ))
                            }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .when(has_active_trace, |row| {
                                if tight_pulse {
                                    row.child(
                                        ui::icon_button("clear-canvas-trace", IconName::Close, ui)
                                            .tooltip(ui::tooltip(tr("Clear path"), None))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.clear_trace(cx);
                                            })),
                                    )
                                } else {
                                    row.child(
                                        ui::text_button(
                                            "clear-canvas-trace",
                                            tr("Clear path"),
                                            false,
                                            ui,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.clear_trace(cx);
                                            }),
                                        ),
                                    )
                                }
                            })
                            .when(total_approvals > 0 && split_layout, |row| {
                                row.child(ui::badge(
                                    trn(
                                        total_approvals,
                                        "{n} awaiting approval",
                                        "{n} awaiting approval",
                                    ),
                                    ui.warning,
                                ))
                            })
                            .when(keep_awake, |row| {
                                row.child(
                                    div()
                                        .h(px(18.))
                                        .px_1p5()
                                        .rounded(px(9.))
                                        .bg(UiColors::tint(ui.success, 0.14))
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(ui.success)
                                        .child(icon(IconName::Bolt, ui.success).size(px(10.)))
                                        .child(tr("Keep awake")),
                                )
                            })
                            .child(
                                ui::icon_button("collapse-pulse", IconName::ChevronDown, ui)
                                    .tooltip(ui::tooltip(tr("Collapse Pulse"), None))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.pulse_open = false;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            // Body
            .child(if split_layout {
                self.render_pulse_split_body(
                    &runs,
                    &approvals,
                    private_count,
                    &queue,
                    &digest,
                    ui,
                    cx,
                )
                .into_any_element()
            } else {
                let active_tab = self.pulse_tab;
                div()
                    .id("pulse-body-narrow")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_2p5()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .map(|body| match active_tab {
                        PulseTab::Approvals => {
                            self.render_approvals_list(body, &approvals, private_count, ui, cx)
                        }
                        PulseTab::Runs => self.render_runs_list(body, &runs, ui, cx),
                        PulseTab::Queue => {
                            self.render_queue_digest_list(body, &queue, &digest, ui, cx)
                        }
                    })
                    .into_any_element()
            });

        if !self.pulse_open {
            Some(motion::inert(panel).into_any_element())
        } else {
            Some(panel.into_any_element())
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_pulse_split_body(
        &self,
        runs: &[RunLogEntry],
        approvals: &[ApprovalSummary],
        private_count: usize,
        queue: &[flux_flow::QueuedEvent],
        digest: &[flux_flow::DigestEntry],
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let total_approvals = approvals.len() + private_count;
        let queue_total = queue.len() + digest.len();
        let right_view = self.pulse_right_view;

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_row()
            // Left column: recent runs (a click highlights the run's path on the canvas)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex_none()
                            .px_3()
                            .pt_1p5()
                            .pb_1()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(ui::section_label(tr("Recent runs"), ui))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(ui.dim)
                                    .child(tr("Trace")),
                            ),
                    )
                    .child(
                        self.render_runs_list(
                            div()
                                .id("pulse-runs-col")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .px_2()
                                .pb_2()
                                .flex()
                                .flex_col()
                                .gap_1(),
                            runs,
                            ui,
                            cx,
                        ),
                    ),
            )
            // Right column: Approvals & Queue/Digest
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .border_l_1()
                    .border_color(ui.divider)
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex_none()
                            .px_3()
                            .pt_1p5()
                            .pb_1()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(self.pulse_right_pill(
                                        "pulse-right-approvals",
                                        PulseRightView::Approvals,
                                        tr("Approvals"),
                                        total_approvals,
                                        ui.warning,
                                        right_view == PulseRightView::Approvals,
                                        ui,
                                        cx,
                                    ))
                                    .child(self.pulse_right_pill(
                                        "pulse-right-queue",
                                        PulseRightView::QueueDigest,
                                        tr("Queue & Digest"),
                                        queue_total,
                                        ui.info,
                                        right_view == PulseRightView::QueueDigest,
                                        ui,
                                        cx,
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(ui.cyan)
                                    .child(tr("Synced with Flux Remote")),
                            ),
                    )
                    .child({
                        let body = div()
                            .id("pulse-right-col")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .px_2p5()
                            .pb_2()
                            .flex()
                            .flex_col()
                            .gap_2();
                        match right_view {
                            PulseRightView::Approvals => {
                                self.render_approvals_list(body, approvals, private_count, ui, cx)
                            }
                            PulseRightView::QueueDigest => {
                                self.render_queue_digest_list(body, queue, digest, ui, cx)
                            }
                        }
                    }),
            )
    }

    #[allow(clippy::too_many_arguments)]
    fn pulse_right_pill(
        &self,
        id: &'static str,
        target: PulseRightView,
        label: &'static str,
        count: usize,
        badge_color: Hsla,
        active: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .px_1p5()
            .py(px(2.))
            .rounded(px(RADIUS_XS))
            .flex()
            .items_center()
            .gap_1()
            .cursor_pointer()
            .text_size(px(theme::TEXT_XS))
            .when(active, |d| {
                d.bg(ui.accent_soft)
                    .text_color(ui.accent_text)
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .when(!active, |d| {
                d.text_color(ui.dim)
                    .font_weight(FontWeight::MEDIUM)
                    .hover(move |s| s.text_color(ui.foreground))
            })
            .child(label)
            .when(count > 0, |d| {
                d.child(ui::badge(count.to_string(), badge_color))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.pulse_right_view = target;
                cx.notify();
            }))
    }

    /// Floating bottom dock gliding smoothly above the Pulse sheet (`+ Block`, Undo/Redo, zoom,
    /// `Fit`, `Align`, `Pulse`).
    pub(super) fn render_bottom_dock(
        &self,
        metrics: OverlayMetrics,
        style: UiStyle,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pending_count = self
            .model(cx)
            .map(|m| {
                let s = m.read(cx).snapshot();
                s.pending_approvals.len() + s.private_approvals.len()
            })
            .unwrap_or(0);
        let zoom_pct = format!("{}%", (self.camera.zoom * 100.0).round() as i32);
        let can_undo = self.can_undo();
        let can_redo = self.can_redo();
        let has_nodes = self.current_flow(cx).is_some_and(|f| !f.nodes.is_empty());
        let can_group = !self.selected_node_ids().is_empty();
        let builder_agent = self
            .visible_builder()
            .map(|b| b.agent_name.clone())
            .unwrap_or_else(|| builder_agent_short_name(cx));
        let builder_label = trf("Build with {0}", &[&builder_agent]);
        let builder_busy = self
            .visible_builder()
            .is_some_and(|b| b.session.read(cx).model().is_working());

        let closed_bottom = if style == UiStyle::Flat {
            10.0
        } else {
            metrics.margin
        };
        let open_bottom = metrics.margin + metrics.pulse_h + 10.0;
        let dock_bottom = motion::lerp(closed_bottom, open_bottom, metrics.pulse_t);
        let pulse_label = if self.pulse_open {
            tr("Pulse ▾")
        } else {
            tr("Pulse ▴")
        };

        // Horizontally center inside the visible canvas band between left menu and right inspector.
        let band_left = metrics.pulse_left();
        let band_right = motion::lerp(
            metrics.margin,
            metrics.margin + metrics.inspector_w + 10.0,
            metrics.inspector_t,
        );
        let band_w = metrics.viewport_w - band_left - band_right;
        let compact_dock = band_w < 680.0;
        let ultra_compact = band_w < 420.0;

        div()
            .absolute()
            .bottom(px(dock_bottom))
            .left(px(band_left))
            .right(px(band_right))
            .flex()
            .justify_center()
            .child(
                floating_bar(style, ui)
                    .when(compact_dock, |b| b.px_1p5().py_1().gap_1())
                    .when(!compact_dock, |b| b.px_2().py_1().gap_1p5())
                    .flex()
                    .items_center()
                    // Primary `+ Block` picker button
                    .child(
                        div()
                            .id("dock-add-block")
                            .h(px(24.))
                            .when(ultra_compact, |b| b.w(px(26.)).justify_center())
                            .when(!ultra_compact, |b| b.px_2().gap_1())
                            .rounded(px(RADIUS_SM))
                            .bg(ui.accent)
                            .flex()
                            .items_center()
                            .text_size(px(theme::TEXT_XS))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui.on_accent)
                            .cursor_pointer()
                            .hover(move |s| s.bg(UiColors::tint(ui.accent, 0.88)))
                            .tooltip(ui::tooltip(tr("Add block"), None))
                            .child(icon(IconName::Plus, ui.on_accent).size(px(12.)))
                            .when(!ultra_compact, |b| b.child(tr("Block")))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_block_picker(None, window, cx);
                            })),
                    )
                    // AI Workflow Builder button ("Build with Claude / Gemini")
                    .child(
                        div()
                            .id("dock-ai-builder")
                            .h(px(24.))
                            .when(compact_dock, |b| b.w(px(26.)).justify_center())
                            .when(!compact_dock, |b| b.px_2().gap_1p5())
                            .rounded(px(RADIUS_SM))
                            .border_1()
                            .border_color(UiColors::tint(ui.accent, 0.48))
                            .bg(ui.accent_soft)
                            .flex()
                            .items_center()
                            .text_size(px(theme::TEXT_XS))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ui.accent_text)
                            .cursor_pointer()
                            .hover(move |s| s.bg(UiColors::tint(ui.accent, 0.22)))
                            .tooltip(ui::tooltip(builder_label.clone(), None))
                            .child(self.builder_icon(ui, cx))
                            .when(!compact_dock, |b| {
                                b.child(if builder_busy {
                                    tr("Building…").to_string()
                                } else {
                                    builder_label
                                })
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                if this.step_chat.is_some() {
                                    // From an agent step's chat back to the builder.
                                    this.step_chat = None;
                                    this.open_ai_builder(window, cx);
                                } else if this.builder_visible() {
                                    this.close_ai_builder(window, cx);
                                } else {
                                    this.open_ai_builder(window, cx);
                                }
                            })),
                    )
                    .child(div().w(px(1.)).h(px(16.)).bg(ui.divider))
                    // Undo / Redo buttons
                    .child(
                        ui::icon_button("dock-undo", IconName::Rollback, ui)
                            .when(!can_undo, |b| b.opacity(0.35))
                            .tooltip(ui::tooltip(tr("Undo"), ui::shortcut_for(&Undo, cx)))
                            .on_click(cx.listener(|this, _, _, cx| this.undo(cx))),
                    )
                    .child(
                        ui::icon_button("dock-redo", IconName::Forward, ui)
                            .when(!can_redo, |b| b.opacity(0.35))
                            .tooltip(ui::tooltip(tr("Redo"), ui::shortcut_for(&Redo, cx)))
                            .on_click(cx.listener(|this, _, _, cx| this.redo(cx))),
                    )
                    .when(!ultra_compact, |bar| {
                        bar.child(div().w(px(1.)).h(px(16.)).bg(ui.divider))
                            .child(
                                ui::icon_button("dock-zoom-out", IconName::Minus, ui)
                                    .tooltip(ui::tooltip(tr("Zoom out"), None))
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.zoom_step(false, cx)),
                                    ),
                            )
                            .child(
                                div()
                                    .id("dock-zoom-reset")
                                    .min_w(px(if compact_dock { 34.0 } else { 40.0 }))
                                    .h(px(24.))
                                    .px_1()
                                    .rounded(px(RADIUS_XS))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(theme::TEXT_XS))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ui.text_muted)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
                                    .tooltip(ui::tooltip(tr("Reset zoom to 100%"), None))
                                    .child(zoom_pct)
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.reset_zoom_100(cx)),
                                    ),
                            )
                            .child(
                                ui::icon_button("dock-zoom-in", IconName::Plus, ui)
                                    .tooltip(ui::tooltip(tr("Zoom in"), None))
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.zoom_step(true, cx)),
                                    ),
                            )
                    })
                    .child(
                        div()
                            .id("dock-fit-view")
                            .h(px(24.))
                            .when(compact_dock, |b| b.w(px(26.)).justify_center())
                            .when(!compact_dock, |b| b.px_2().gap_1())
                            .rounded(px(RADIUS_SM))
                            .border_1()
                            .border_color(ui.input_border)
                            .bg(ui.hover)
                            .flex()
                            .items_center()
                            .text_size(px(theme::TEXT_XS))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ui.foreground)
                            .cursor_pointer()
                            .hover(move |s| s.bg(ui.pressed))
                            .tooltip(ui::tooltip(tr("Fit"), None))
                            .child(icon(IconName::Fit, ui.text_muted).size(px(12.)))
                            .when(!compact_dock, |b| b.child(tr("Fit")))
                            .on_click(cx.listener(|this, _, _, cx| this.fit_view(cx))),
                    )
                    .child(
                        div()
                            .id("dock-auto-layout")
                            .h(px(24.))
                            .when(compact_dock, |b| b.w(px(26.)).justify_center())
                            .when(!compact_dock, |b| b.px_2().gap_1())
                            .rounded(px(RADIUS_SM))
                            .border_1()
                            .border_color(ui.input_border)
                            .bg(ui.hover)
                            .flex()
                            .items_center()
                            .text_size(px(theme::TEXT_XS))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ui.foreground)
                            .when(!has_nodes, |b| b.opacity(0.42))
                            .cursor_pointer()
                            .hover(move |s| s.bg(ui.pressed))
                            .tooltip(ui::tooltip(tr("Auto-layout blocks"), None))
                            .child(icon(IconName::LayoutSplit, ui.text_muted).size(px(12.)))
                            .when(!compact_dock, |b| b.child(tr("Align")))
                            .on_click(cx.listener(|this, _, _, cx| this.auto_layout_current(cx))),
                    )
                    // Group the selected blocks (⌘G), `groups.rs`
                    .child(
                        div()
                            .id("dock-group")
                            .h(px(24.))
                            .when(compact_dock, |b| b.w(px(26.)).justify_center())
                            .when(!compact_dock, |b| b.px_2().gap_1())
                            .rounded(px(RADIUS_SM))
                            .border_1()
                            .border_color(ui.input_border)
                            .bg(ui.hover)
                            .flex()
                            .items_center()
                            .text_size(px(theme::TEXT_XS))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ui.foreground)
                            .when(!can_group, |b| b.opacity(0.42))
                            .when(can_group, |b| {
                                b.cursor_pointer().hover(move |s| s.bg(ui.pressed))
                            })
                            .tooltip(ui::tooltip(
                                tr("Group selected blocks"),
                                ui::shortcut_for(&super::groups::GroupSelection, cx),
                            ))
                            .child(icon(IconName::Board, ui.text_muted).size(px(12.)))
                            .when(!compact_dock, |b| b.child(tr("Group")))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.group_selection(window, cx);
                            })),
                    )
                    .child(div().w(px(1.)).h(px(16.)).bg(ui.divider))
                    .child(
                        div()
                            .id("dock-toggle-pulse")
                            .h(px(24.))
                            .px_2()
                            .rounded(px(RADIUS_SM))
                            .border_1()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_size(px(theme::TEXT_XS))
                            .font_weight(FontWeight::MEDIUM)
                            .cursor_pointer()
                            .when(self.pulse_open, |b| {
                                b.bg(ui.accent_soft)
                                    .border_color(UiColors::tint(ui.accent, 0.48))
                                    .text_color(ui.accent_text)
                            })
                            .when(!self.pulse_open, |b| {
                                b.bg(ui.hover)
                                    .border_color(ui.input_border)
                                    .text_color(ui.foreground)
                                    .hover(move |s| s.bg(ui.pressed))
                            })
                            .child(pulse_label)
                            .when(pending_count > 0, |b| {
                                b.child(ui::badge(pending_count.to_string(), ui.warning))
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_pulse(cx);
                            })),
                    ),
            )
    }

    /// Centered Block Picker modal (`+ Block` in dock, mid-wire `+` insert, or empty canvas).
    pub(super) fn render_block_picker(
        &self,
        metrics: OverlayMetrics,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.picker_open {
            return None;
        }
        let inserting_wire = self.picker_insert_edge.is_some();
        let query = self.picker_search_input.read(cx).text().to_lowercase();
        let groups = self.catalog_groups(ui, cx);

        let mut filtered_groups: Vec<(String, Vec<(usize, CatalogItem)>)> = Vec::new();
        let mut flat_idx = 0usize;
        for (group_name, items) in groups {
            let matched: Vec<(usize, CatalogItem)> = items
                .into_iter()
                .filter(|item| {
                    if inserting_wire && item.is_trigger {
                        return false;
                    }
                    query.is_empty()
                        || item.title.to_lowercase().contains(&query)
                        || item.subtitle.to_lowercase().contains(&query)
                        || item.source.to_lowercase().contains(&query)
                        || group_name.to_lowercase().contains(&query)
                })
                .map(|item| {
                    let i = flat_idx;
                    flat_idx += 1;
                    (i, item)
                })
                .collect();
            if !matched.is_empty() {
                filtered_groups.push((group_name, matched));
            }
        }
        let selected_idx = if flat_idx == 0 {
            0
        } else {
            self.picker_selected.min(flat_idx - 1)
        };
        let panel_w = (metrics.viewport_w - 32.0).clamp(280.0, 520.0);
        let max_h = (metrics.viewport_h - 84.0).clamp(220.0, 480.0);

        // Build flat direct children so `ScrollHandle::scroll_to_item` keeps ↑/↓ selection in view.
        let mut picker_children: Vec<AnyElement> = Vec::new();
        let mut selected_child_ix: Option<usize> = None;
        for (group_idx, (group_name, items)) in filtered_groups.into_iter().enumerate() {
            picker_children.push(
                div()
                    .px_2()
                    .when(group_idx > 0, |el| el.pt_1p5())
                    .child(ui::section_label(group_name, ui))
                    .into_any_element(),
            );
            for (idx, item) in items {
                let is_sel = idx == selected_idx;
                if is_sel {
                    selected_child_ix = Some(picker_children.len());
                }
                let pick_id = item.id.clone();
                picker_children.push(
                    div()
                        .id(SharedString::from(format!("picker-item-{}", item.id)))
                        .px_2p5()
                        .py_2()
                        .rounded(px(RADIUS_MD))
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .cursor_pointer()
                        .when(is_sel, |row| row.bg(ui.list_selected))
                        .when(!is_sel, |row| row.hover(move |s| s.bg(ui.hover)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            let edge = this.picker_insert_edge.take();
                            this.close_block_picker(window, cx);
                            this.spawn_catalog_item(&pick_id, None, edge, cx);
                        }))
                        .child(
                            div()
                                .flex_none()
                                .size(px(28.))
                                .rounded(px(7.))
                                .bg(UiColors::tint(item.color, 0.16))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon(item.icon, item.color).size(px(14.))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(theme::TEXT_SM))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(ui.foreground)
                                        .child(item.title),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(theme::TEXT_XS))
                                        .text_color(ui.dim)
                                        .child(item.subtitle),
                                ),
                        )
                        .child(ui::badge(item.source, ui.text_muted))
                        .into_any_element(),
                );
            }
        }
        if self.picker_needs_scroll.take()
            && let Some(child_ix) = selected_child_ix
        {
            self.picker_scroll_handle.scroll_to_item(child_ix);
        }

        Some(
            div()
                .id("flows-block-picker-backdrop")
                .occlude()
                .absolute()
                .inset_0()
                .bg(UiColors::tint(ui.shadow, 0.42))
                .flex()
                .items_start()
                .justify_center()
                .pt(px(56.))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.close_block_picker(window, cx);
                    }),
                )
                .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .id("flows-block-picker-panel")
                        .w(px(panel_w))
                        .max_h(px(max_h))
                        .rounded(px(RADIUS_XL))
                        .bg(ui.elevated)
                        .border_1()
                        .border_color(ui.elevated_border)
                        .shadow(ui::popover_shadow(ui))
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(ui::sheen(ui, RADIUS_XL))
                        // Top search header
                        .child(
                            div()
                                .flex_none()
                                .px_3()
                                .py_2p5()
                                .border_b_1()
                                .border_color(ui.divider)
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(icon(IconName::Plus, ui.accent_text).size(px(14.)))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(self.picker_search_input.clone()),
                                )
                                .when(inserting_wire, |hd| {
                                    hd.child(ui::badge(tr("Insert into wire"), ui.accent))
                                })
                                .child(
                                    div()
                                        .px_1p5()
                                        .py(px(2.))
                                        .rounded(px(RADIUS_XS))
                                        .bg(ui.input_background)
                                        .border_1()
                                        .border_color(ui.divider)
                                        .text_size(px(10.5))
                                        .text_color(ui.text_muted)
                                        .child("Esc"),
                                ),
                        )
                        // Grouped block list
                        .child(
                            div()
                                .id("flows-block-picker-list")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .track_scroll(&self.picker_scroll_handle)
                                .p_2()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .when(picker_children.is_empty(), |col| {
                                    col.child(
                                        div()
                                            .py_4()
                                            .text_center()
                                            .text_size(px(theme::TEXT_SM))
                                            .text_color(ui.text_muted)
                                            .child(tr("No matching blocks.")),
                                    )
                                })
                                .children(picker_children),
                        ),
                )
                .into_any_element(),
        )
    }

    /// The builder chat panel in the right slot (`Build with Claude / Gemini`): the workflow's
    /// chat, or the empty state — what to build, examples, and (before the first message) edit
    /// the open workflow or make a new one. It slides out while the Inspector is open.
    pub(super) fn render_builder_panel(
        &self,
        metrics: OverlayMetrics,
        builder_t: f32,
        style: UiStyle,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if builder_t <= 0.001 {
            return None;
        }
        let builder = self.visible_builder();
        let agent_name = builder
            .map(|b| b.agent_name.clone())
            .unwrap_or_else(|| builder_agent_short_name(cx));
        let flat = style == UiStyle::Flat;
        let top = if flat { 0.0 } else { metrics.margin + 46.0 };
        let right = if flat { 0.0 } else { metrics.margin };
        let bottom_closed = if flat { 0.0 } else { metrics.margin };
        let bottom_open = if flat {
            metrics.pulse_h
        } else {
            metrics.margin + metrics.pulse_h + 10.0
        };
        let bottom = motion::lerp(bottom_closed, bottom_open, metrics.pulse_t);
        let width = super::editor::builder_panel_width(metrics.viewport_w);
        let slide_x = (width + right + 12.0) * (1.0 - builder_t);

        let header = div()
            .flex_none()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(ui.divider)
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_none()
                            .size(px(22.))
                            .rounded(px(7.))
                            .bg(ui.accent_soft)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(self.builder_icon(ui, cx)),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(theme::TEXT_SM))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui.foreground)
                            .child(trf("Building with {0}", &[&agent_name])),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1()
                    .when(builder.is_some(), |row| {
                        row.child(
                            ui::icon_button("builder-new-chat", IconName::Plus, ui)
                                .tooltip(ui::tooltip(tr("New chat"), None))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.restart_builder_chat(window, cx);
                                })),
                        )
                    })
                    .child(
                        ui::icon_button("builder-close", IconName::Close, ui)
                            .tooltip(ui::tooltip(tr("Hide"), Some("Esc".into())))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close_ai_builder(window, cx);
                            })),
                    ),
            );

        let body = match builder {
            Some(builder) => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(builder.chat.clone())
                .into_any_element(),
            None => self.render_builder_empty_state(ui, cx).into_any_element(),
        };

        let (header, body) = match &self.step_chat {
            Some(step) => self.step_chat_parts(step, ui, cx),
            None => (header.into_any_element(), body),
        };
        let panel = overlay_panel(style, ui)
            .id("flows-builder-panel")
            .absolute()
            .top(px(top))
            .right(px(right - slide_x))
            .bottom(px(bottom))
            .w(px(width))
            .opacity(builder_t.clamp(0.0, 1.0))
            .when(flat, |d| d.border_l_1().border_color(ui.island_border))
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(header)
            .child(body);
        if self.builder_visible() {
            Some(panel.into_any_element())
        } else {
            Some(motion::inert(panel).into_any_element())
        }
    }

    /// The panel's header and body for an agent step's chat («Chat ↗»): read-only.
    fn step_chat_parts(
        &self,
        step: &super::builder_chat::StepChat,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> (AnyElement, AnyElement) {
        let tab_button = step.chat.as_ref().map(|chat| {
            let session = chat.read(cx).session().clone();
            ui::icon_button("step-chat-tab", IconName::ArrowUpRight, ui)
                .tooltip(ui::tooltip(tr("Open in a tab"), None))
                .on_click(cx.listener(move |_, _, _, cx| {
                    let session = session.clone();
                    // After the click: the window is busy dispatching it.
                    cx.defer(move |cx| service::open_session_tab(session, cx));
                }))
        });
        let header = div()
            .flex_none()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(ui.divider)
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_none()
                            .size(px(22.))
                            .rounded(px(7.))
                            .bg(ui.accent_soft)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(IconName::Chat, ui.accent_text).size(px(12.))),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(theme::TEXT_SM))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui.foreground)
                            .child(format!("{} · {}", step.title, step.agent)),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1()
                    .children(tab_button)
                    .child(
                        ui::icon_button("step-chat-close", IconName::Close, ui)
                            .tooltip(ui::tooltip(tr("Close"), Some("Esc".into())))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close_step_chat(window, cx);
                            })),
                    ),
            )
            .into_any_element();
        let unavailable = step
            .chat
            .as_ref()
            .is_none_or(|chat| chat.read(cx).session().read(cx).history_failed());
        let body = if unavailable {
            div()
                .flex_1()
                .p_4()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(tr("The history of this step is unavailable."))
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .children(step.chat.clone())
                .into_any_element()
        };
        (header, body)
    }

    /// The builder panel before a chat: the request field, examples, and the mode.
    fn render_builder_empty_state(&self, ui: UiColors, cx: &mut Context<Self>) -> impl IntoElement {
        let has_current_nodes = self.current_flow(cx).is_some_and(|f| !f.nodes.is_empty());
        let is_edit = has_current_nodes && self.ai_builder_mode == AiBuilderMode::EditCurrent;
        let examples: Vec<String> = if is_edit {
            vec![
                tr("Add Quiet Hours 23:00–09:00 before the agent").to_string(),
                tr("Insert a Project check block running cargo test and notify on failure")
                    .to_string(),
                tr("Add a Human approval step before sending").to_string(),
            ]
        } else {
            vec![
                tr("Every weekday at 09:00 create a git worktree, run cargo test, and notify on failure")
                    .to_string(),
                tr("Every 60 minutes inspect open tasks in an isolated worktree and send a report")
                    .to_string(),
                tr("Summarize incoming messages, filter with a fast router, and prepare a draft for approval")
                    .to_string(),
            ]
        };
        let mode_chip =
            |id: &'static str, label: &'static str, active: bool, mode: AiBuilderMode| {
                div()
                    .id(id)
                    .px_2()
                    .py(px(3.))
                    .rounded(px(RADIUS_SM))
                    .border_1()
                    .text_size(px(theme::TEXT_XS))
                    .cursor_pointer()
                    .when(active, |d| {
                        d.border_color(UiColors::tint(ui.accent, 0.50))
                            .bg(ui.accent_soft)
                            .text_color(ui.accent_text)
                            .font_weight(FontWeight::MEDIUM)
                    })
                    .when(!active, |d| {
                        d.border_color(ui.input_border)
                            .bg(ui.input_background)
                            .text_color(ui.text_muted)
                            .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
                    })
                    .child(tr(label))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.ai_builder_mode = mode;
                        cx.notify();
                    }))
            };
        div()
            .id("flows-builder-empty")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_3()
            .flex()
            .flex_col()
            .gap_2p5()
            .child(
                div()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .child(tr(
                        "Describe the automation. The agent asks what is unclear and puts each version on the canvas.",
                    )),
            )
            .when(has_current_nodes, |col| {
                col.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(mode_chip(
                            "ai-mode-edit",
                            "Edit current",
                            is_edit,
                            AiBuilderMode::EditCurrent,
                        ))
                        .child(mode_chip(
                            "ai-mode-new",
                            "New flow",
                            !is_edit,
                            AiBuilderMode::CreateNew,
                        )),
                )
            })
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(self.ai_builder_input.clone()),
            )
            .when_some(self.ai_builder_error.clone(), |col, err| {
                col.child(
                    div()
                        .p_2()
                        .rounded(px(RADIUS_SM))
                        .bg(UiColors::tint(ui.error, 0.12))
                        .border_1()
                        .border_color(UiColors::tint(ui.error, 0.36))
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.error)
                        .child(err),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.dim)
                            .child(icon(IconName::Shield, ui.success).size(px(12.)))
                            .child(
                                div()
                                    .truncate()
                                    .child(tr("Approval stays required · ⌘Z to undo")),
                            ),
                    )
                    .child(
                        ui::primary_button(
                            "ai-builder-submit",
                            if is_edit {
                                tr("Update workflow")
                            } else {
                                tr("Build workflow")
                            },
                            true,
                            ui,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.submit_ai_builder(window, cx);
                        })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.dim)
                            .child(tr("Examples")),
                    )
                    .children(examples.into_iter().enumerate().map(|(i, ex)| {
                        let fill = ex.clone();
                        div()
                            .id(("ai-example", i))
                            .px_2p5()
                            .py_1p5()
                            .rounded(px(RADIUS_SM))
                            .bg(ui.input_background)
                            .border_1()
                            .border_color(ui.divider)
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.text_muted)
                            .cursor_pointer()
                            .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
                            .child(ex)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.ai_builder_input
                                    .update(cx, |inp, cx| inp.set_text(&fill, cx));
                                this.ai_builder_error = None;
                                cx.notify();
                            }))
                    })),
            )
            .when(self.builder_new.is_some() && !self.builder_show_new, |col| {
                col.child(
                    div()
                        .id("builder-back-to-new")
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.accent_text)
                        .cursor_pointer()
                        .child(tr("Back to the new workflow's chat"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.builder_show_new = true;
                            cx.notify();
                        })),
                )
            })
    }

    /// Floating drag preview following the cursor while dragging a block from the sidebar onto
    /// the canvas.
    pub(super) fn render_catalog_drag_ghost(&self, ui: UiColors) -> Option<AnyElement> {
        let Some(CanvasInteraction::CatalogDrag(drag)) = &self.interaction else {
            return None;
        };
        if !drag.moved {
            return None;
        }
        let vp = self.viewport_bounds.get();
        let x = f32::from(drag.cursor_window.x - vp.origin.x) - 88.0;
        let y = f32::from(drag.cursor_window.y - vp.origin.y) - 18.0;
        Some(
            motion::inert(
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .px_3()
                    .py_1p5()
                    .rounded(px(10.))
                    .bg(ui.elevated)
                    .border_1()
                    .border_color(ui.accent)
                    .shadow(ui::popover_shadow(ui))
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icon(drag.icon, drag.color).size(px(14.)))
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ui.foreground)
                            .whitespace_nowrap()
                            .child(drag.title.clone()),
                    )
                    .child(ui::badge(drag.source.clone(), ui.text_muted)),
            )
            .into_any_element(),
        )
    }

    /// Compact floating approval toast when Pulse is collapsed and at least one draft awaits review.
    pub(super) fn render_floating_approval_toast(
        &self,
        metrics: OverlayMetrics,
        style: UiStyle,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.pulse_open || self.inspector_open {
            return None;
        }
        let (regular, private_count) = {
            let model = self.model(cx)?;
            let snap = model.read(cx).snapshot();
            (
                snap.pending_approvals.first().cloned(),
                snap.private_approvals.len(),
            )
        };
        let Some(approval) = regular else {
            if private_count == 0 {
                return None;
            }
            return Some(
                floating_bar(style, ui)
                    .absolute()
                    .right(px(metrics.margin.max(12.0)))
                    .bottom(px(metrics.margin.max(12.0) + 46.0))
                    .w(px((metrics.viewport_w * 0.42).clamp(240.0, 340.0)))
                    .p_3()
                    .border_color(UiColors::tint(ui.warning, 0.50))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap_1p5()
                            .child(
                                icon(IconName::Hidden, ui.warning)
                                    .size(px(13.))
                                    .flex_none()
                                    .mt(px(2.)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(theme::TEXT_SM))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ui.foreground)
                                    .child(service::private_approval_title(private_count)),
                            ),
                    )
                    .child(
                        div()
                            .p_2()
                            .rounded(px(RADIUS_SM))
                            .bg(ui.input_background)
                            .border_1()
                            .border_color(ui.divider)
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.text_muted)
                            .child(tr(
                                "Open the hidden chat in FluxGram after entering your passphrase to send or reject.",
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .child(
                                div()
                                    .id("toast-open-pulse-private")
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(ui.accent_text)
                                    .cursor_pointer()
                                    .hover(|s| s.underline())
                                    .child(tr("Open Pulse"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.pulse_open = true;
                                        this.pulse_tab = PulseTab::Approvals;
                                        this.pulse_right_view = PulseRightView::Approvals;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .into_any_element(),
            );
        };

        let approve_id = approval.approval_id.clone();
        let reject_id = approval.approval_id.clone();
        let header = if approval.channel.is_empty() {
            approval.title.clone()
        } else {
            approval.channel.clone()
        };

        Some(
            floating_bar(style, ui)
                .absolute()
                .right(px(metrics.margin.max(12.0)))
                .bottom(px(metrics.margin.max(12.0) + 46.0))
                .w(px((metrics.viewport_w * 0.42).clamp(240.0, 340.0)))
                .p_3()
                .border_color(UiColors::tint(ui.warning, 0.50))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(icon(IconName::Shield, ui.warning).size(px(13.)))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(theme::TEXT_SM))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(ui.foreground)
                                .child(header),
                        )
                        .when(approval.tainted, |r| {
                            r.child(ui::badge(tr("Foreign text"), ui.warning))
                        }),
                )
                .child(
                    div()
                        .p_2()
                        .rounded(px(RADIUS_SM))
                        .bg(ui.input_background)
                        .border_1()
                        .border_color(ui.divider)
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.foreground)
                        .child(truncate_preview(&approval.draft_text, 140)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            ui::primary_button("toast-approve", tr("Send"), true, ui).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.send_approval(approve_id.clone(), cx);
                                }),
                            ),
                        )
                        .child(
                            ui::text_button("toast-reject", tr("Reject"), true, ui).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(model) = this.model(cx) {
                                        model.update(cx, |m, cx| {
                                            m.resolve_approval(
                                                reject_id.clone(),
                                                ApprovalResolution::Reject,
                                                cx,
                                            );
                                        });
                                    }
                                }),
                            ),
                        )
                        .child(
                            div()
                                .id("toast-open-pulse")
                                .ml_auto()
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.accent_text)
                                .cursor_pointer()
                                .hover(|s| s.underline())
                                .child(tr("Edit in Pulse"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.pulse_open = true;
                                    this.pulse_tab = PulseTab::Approvals;
                                    this.pulse_right_view = PulseRightView::Approvals;
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element(),
        )
    }

    // --- Shared Pulse list renderers ---

    #[allow(clippy::too_many_arguments)]
    fn pulse_tab_button(
        &self,
        id: &'static str,
        tab: PulseTab,
        label: &'static str,
        count: usize,
        badge_color: Hsla,
        compact: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.pulse_tab == tab;
        div()
            .id(id)
            .flex_none()
            .when(compact, |el| el.px_1p5())
            .when(!compact, |el| el.px_2())
            .py(px(3.))
            .rounded(px(RADIUS_SM))
            .flex()
            .items_center()
            .gap_1()
            .cursor_pointer()
            .whitespace_nowrap()
            .text_size(px(theme::TEXT_XS))
            .when(active, |el| {
                el.bg(ui.accent_soft)
                    .text_color(ui.accent_text)
                    .font_weight(FontWeight::MEDIUM)
            })
            .when(!active, |el| {
                el.text_color(ui.text_muted)
                    .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
            })
            .child(label)
            .when(count > 0, |el| {
                el.child(ui::badge(count.to_string(), badge_color))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.pulse_tab = tab;
                cx.notify();
            }))
    }

    fn render_approvals_list(
        &self,
        container: gpui::Stateful<gpui::Div>,
        approvals: &[ApprovalSummary],
        private_count: usize,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        if approvals.is_empty() && private_count == 0 {
            return container.child(
                div()
                    .py_3()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(tr("No drafts awaiting approval.")),
            );
        }
        container
            .when(private_count > 0, |list| {
                list.child(
                    div()
                        .p_2p5()
                        .rounded(px(RADIUS_MD))
                        .border_1()
                        .border_color(UiColors::tint(ui.warning, 0.34))
                        .bg(UiColors::tint(ui.warning, 0.06))
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .flex()
                                .items_start()
                                .gap_1p5()
                                .child(
                                    icon(IconName::Hidden, ui.warning)
                                        .size(px(13.))
                                        .flex_none()
                                        .mt(px(2.)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(theme::TEXT_SM))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(ui.foreground)
                                        .child(service::private_approval_title(private_count)),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.text_muted)
                                .child(tr(
                                    "Text and chat stay hidden here. Open the hidden chat in FluxGram after entering your passphrase to send or reject.",
                                )),
                        ),
                )
            })
            .children(approvals.iter().map(|approval| {
            let id = approval.approval_id.clone();
            let approve_id = id.clone();
            let reject_id = id.clone();
            let edit_input = self.draft_edits.get(&id).cloned();
            let header = if approval.channel.is_empty() {
                approval.title.clone()
            } else {
                format!("{} · {}", approval.title, approval.channel)
            };

            div()
                .p_2p5()
                .rounded(px(RADIUS_MD))
                .border_1()
                .border_color(UiColors::tint(ui.warning, 0.34))
                .bg(UiColors::tint(ui.warning, 0.06))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(icon(IconName::Shield, ui.warning).size(px(13.)))
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(theme::TEXT_SM))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(ui.foreground)
                                        .child(header),
                                ),
                        )
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .items_center()
                                .gap_1()
                                .when(approval.tainted, |row| {
                                    row.child(ui::badge(tr("Foreign text"), ui.warning))
                                })
                                .children(approval.target.clone().map(|t| ui::badge(t, ui.dim))),
                        ),
                )
                .child(match edit_input {
                    Some(input) => div().w_full().flex().flex_col().child(input),
                    None => div()
                        .p_2()
                        .rounded(px(RADIUS_SM))
                        .bg(ui.input_background)
                        .border_1()
                        .border_color(ui.divider)
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.foreground)
                        .child(approval.draft_text.clone()),
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .child(
                            ui::text_button(
                                SharedString::from(format!("reject-appr-{id}")),
                                tr("Reject"),
                                true,
                                ui,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if let Some(model) = this.model(cx) {
                                        model.update(cx, |m, cx| {
                                            m.resolve_approval(
                                                reject_id.clone(),
                                                ApprovalResolution::Reject,
                                                cx,
                                            );
                                        });
                                    }
                                },
                            )),
                        )
                        .child(
                            ui::primary_button(
                                SharedString::from(format!("approve-appr-{id}")),
                                tr("Send"),
                                true,
                                ui,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.send_approval(approve_id.clone(), cx);
                                },
                            )),
                        ),
                )
        }))
    }

    fn render_runs_list(
        &self,
        container: gpui::Stateful<gpui::Div>,
        runs: &[RunLogEntry],
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        if runs.is_empty() {
            return container.child(
                div()
                    .py_3()
                    .px_1()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(tr("No completed runs yet.")),
            );
        }
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());

        let flows = self
            .model(cx)
            .map(|m| m.read(cx).snapshot().flows.clone())
            .unwrap_or_default();
        container.children(runs.iter().rev().take(40).map(|entry| {
            let status_color = match entry.status {
                RunStatus::Completed => ui.success,
                RunStatus::Paused | RunStatus::WaitingApproval => ui.warning,
                RunStatus::Failed => ui.error,
                _ => ui.dim,
            };
            let is_highlighted = self.highlighted_run.as_ref() == Some(&entry.run_id);
            let total_ms: u64 = if entry.step_durations_ms.is_empty() {
                entry.finished_at_unix.saturating_sub(entry.started_at_unix) * 1000
            } else {
                entry.step_durations_ms.iter().map(|(_, ms)| *ms).sum()
            };
            let dur_text = format_duration_ms(total_ms);
            let ago_text = relative_time_label(now_unix.saturating_sub(entry.finished_at_unix));
            let is_agent = |id: &flux_flow::NodeId| {
                flows.iter().any(|flow| {
                    flow.id == entry.flow_id
                        && flow
                            .nodes
                            .iter()
                            .any(|n| &n.id == id && matches!(n.kind, flux_flow::NodeKind::Agent(_)))
                })
            };
            let flow_exists = flows.iter().any(|f| f.id == entry.flow_id);
            let chat_target = entry.agent_steps_or_legacy(is_agent).pop();
            let chat_flow = entry.flow_id.clone();
            let run_id_click = entry.run_id.clone();
            let flow_id_click = entry.flow_id.clone();
            let error_preview = (entry.status == RunStatus::Failed)
                .then(|| {
                    self.model(cx)
                        .and_then(|m| m.read(cx).run_io_for(&entry.run_id))
                        .and_then(|io| {
                            io.steps
                                .iter()
                                .rev()
                                .find_map(|s| s.error.as_deref())
                                .and_then(|e| e.lines().map(str::trim).find(|l| !l.is_empty()))
                                .map(str::to_string)
                        })
                })
                .flatten();

            div()
                .id(SharedString::from(format!("pulse-run-{}", entry.run_id.0)))
                .px_2p5()
                .py_1p5()
                .rounded(px(RADIUS_SM))
                .border_1()
                .border_color(if is_highlighted {
                    UiColors::tint(ui.accent, 0.38)
                } else {
                    gpui::transparent_black()
                })
                .when(is_highlighted, |r| r.bg(ui.list_selected))
                .when(flow_exists && !is_highlighted, |r| {
                    r.hover(move |s| s.bg(ui.hover))
                })
                .when(flow_exists, |r| {
                    r.cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.highlight_run(flow_id_click.clone(), run_id_click.clone(), cx);
                        }))
                })
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .size(px(7.))
                        .rounded_full()
                        .bg(status_color),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(theme::TEXT_SM))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(ui.foreground)
                                .child(if entry.summary.is_empty() {
                                    entry.flow_id.0.clone()
                                } else {
                                    localized_run_summary(&entry.summary)
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.dim)
                                .child(ago_text)
                                .child("·")
                                .child(dur_text)
                                .when(entry.private, |r| r.child("·").child(tr("Private"))),
                        )
                        .children(error_preview.map(|err| {
                            div()
                                .truncate()
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.error)
                                .child(err)
                        })),
                )
                .child(ui::badge(run_status_label(&entry.status), status_color))
                .children(chat_target.map(|step| {
                    let run_id = entry.run_id.0.clone();
                    let flow_id = chat_flow.clone();
                    ui::text_button(
                        SharedString::from(format!("open-chat-{run_id}")),
                        tr("Chat ↗"),
                        false,
                        ui,
                    )
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.open_step_chat(&flow_id, step.clone(), window, cx);
                    }))
                }))
        }))
    }

    fn render_queue_digest_list(
        &self,
        container: gpui::Stateful<gpui::Div>,
        queue: &[flux_flow::QueuedEvent],
        digest: &[flux_flow::DigestEntry],
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        if queue.is_empty() && digest.is_empty() {
            return container.child(
                div()
                    .py_3()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(tr("Nothing is paused or waiting in the offline digest.")),
            );
        }
        container
            .when(!queue.is_empty(), |col| {
                let kill_switch = self
                    .model(cx)
                    .is_some_and(|m| m.read(cx).snapshot().kill_switch);
                col.child(ui::section_label(tr("Paused queue"), ui))
                    .children(queue.iter().map(|item| {
                        // The country check and a missing agent aren't soft limits: running now
                        // would only put the item back.
                        let can_run_now = !kill_switch
                            && !matches!(
                                item.reason,
                                PauseReason::RegionBlocked { .. }
                                    | PauseReason::RegionChecking
                                    | PauseReason::NoReadyAgent
                            );
                        let run_flow = item.flow_id.clone();
                        let run_key = item.coalesce_key.clone();
                        div()
                            .px_2p5()
                            .py_1p5()
                            .rounded(px(RADIUS_SM))
                            .border_1()
                            .border_color(ui.divider)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(theme::TEXT_SM))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(ui.foreground)
                                            .child(item.latest_event.label.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .when(item.coalesced_count > 1, |r| {
                                        r.child(ui::badge(
                                            format!("×{}", item.coalesced_count),
                                            ui.dim,
                                        ))
                                    })
                                    .child(ui::badge(pause_reason_until(&item.reason), ui.warning))
                                    .when(can_run_now, |row| {
                                        row.child(
                                            ui::primary_button(
                                                SharedString::from(format!(
                                                    "run-queued-{}-{}",
                                                    item.flow_id.0, item.coalesce_key
                                                )),
                                                tr("Run now"),
                                                true,
                                                ui,
                                            )
                                            .tooltip(ui::tooltip(
                                                tr("Run without waiting: quiet hours, the pause \
                                                    between replies and the quota reserve don't \
                                                    hold this run"),
                                                None,
                                            ))
                                            .on_click(
                                                cx.listener(move |this, _, _, cx| {
                                                    if let Some(model) = this.model(cx) {
                                                        model.update(cx, |m, cx| {
                                                            m.run_queued_now(
                                                                run_flow.clone(),
                                                                run_key.clone(),
                                                                cx,
                                                            );
                                                        });
                                                    }
                                                }),
                                            ),
                                        )
                                    }),
                            )
                    }))
            })
            .when(!digest.is_empty(), |col| {
                col.child(ui::section_label(tr("While Flux was closed"), ui))
                    .children(digest.iter().map(|entry| {
                        let id = entry.digest_id.clone();
                        let process_id = id.clone();
                        let dismiss_id = id.clone();
                        div()
                            .px_2p5()
                            .py_1p5()
                            .rounded(px(RADIUS_SM))
                            .border_1()
                            .border_color(ui.island_border)
                            .bg(ui.input_background)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(theme::TEXT_SM))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(ui.foreground)
                                            .child(entry.event.label.clone()),
                                    )
                                    .child(ui::badge(digest_reason_label(&entry.reason), ui.info)),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        ui::primary_button(
                                            SharedString::from(format!("process-digest-{id}")),
                                            tr("Process"),
                                            true,
                                            ui,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                if let Some(model) = this.model(cx) {
                                                    model.update(cx, |m, cx| {
                                                        m.process_digest(process_id.clone(), cx);
                                                    });
                                                }
                                            }),
                                        ),
                                    )
                                    .child(
                                        ui::text_button(
                                            SharedString::from(format!("dismiss-digest-{id}")),
                                            tr("Hide"),
                                            false,
                                            ui,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                if let Some(model) = this.model(cx) {
                                                    model.update(cx, |m, cx| {
                                                        m.dismiss_digest(dismiss_id.clone(), cx);
                                                    });
                                                }
                                            }),
                                        ),
                                    ),
                            )
                    }))
            })
    }
}

fn selected_flow_reserves(flow: Option<&Flow>) -> BTreeMap<String, u8> {
    let mut map = BTreeMap::new();
    let Some(flow) = flow else {
        return map;
    };
    for node in &flow.nodes {
        if let NodeKind::QuotaRouter(cfg) = &node.kind {
            for cand in &cfg.agents {
                map.entry(cand.agent_id.clone())
                    .or_insert(cand.reserve_5h_pct);
            }
        }
    }
    map
}

fn flow_source_tags(flow: &Flow, cx: &App) -> Vec<String> {
    let mut tags = Vec::new();
    let mut push_unique = |s: String| {
        if !tags.contains(&s) {
            tags.push(s);
        }
    };
    for node in &flow.nodes {
        match &node.kind {
            NodeKind::Trigger(cfg) => push_unique(plugin_short_name(&cfg.plugin_id, cx)),
            NodeKind::PluginAction(cfg) => push_unique(plugin_short_name(&cfg.plugin_id, cx)),
            NodeKind::Agent(cfg) => match &cfg.agent {
                flux_flow::AgentSelection::Specific { agent_id } => push_unique(agent_id.clone()),
                flux_flow::AgentSelection::FromRouter => push_unique(tr("Agents").to_string()),
            },
            _ => {}
        }
    }
    tags.truncate(3);
    tags
}

fn relative_time_label(age_secs: u64) -> String {
    if age_secs < 45 {
        tr("just now").to_string()
    } else if age_secs < 3600 {
        let mins = (age_secs / 60).max(1);
        trf("{0} min ago", &[&mins.to_string()])
    } else if age_secs < 86_400 {
        let hours = age_secs / 3600;
        trf("{0} h ago", &[&hours.to_string()])
    } else {
        let days = age_secs / 86_400;
        trf("{0} d ago", &[&days.to_string()])
    }
}

fn truncate_preview(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    for _ in 0..max_chars {
        match chars.next() {
            Some(c) => out.push(c),
            None => return out,
        }
    }
    if chars.next().is_some() {
        out.push('…');
    }
    out
}
