use flux_flow::{Flow, Node, NodeKind};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, px};

use crate::model::issues::FlowIssue;
use crate::ui::canvas::{node_kind_line, node_tile};
use crate::ui::editor::{FlowsView, InspectorTab, ResolvedTrace};
use crate::ui::inspector::{insp_field, insp_hint};
use crate::ui::overlays::right_head;
use flux_base::components::{self as ui, NoticeKind};
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::settings::UiStyle;
use flux_base::theme::{self, UiColors};

/// The height of the inspector's segments.
const TABS_HEIGHT: f32 = 28.;
/// What the segments' own frame and the gap between two parts take.
const SEGMENTS_FRAME: f32 = 6.;

impl FlowsView {
    /// The right island: the builder's chat, or the settings of what is selected.
    pub(in crate::ui) fn render_right_island(
        &self,
        flow: Option<&Flow>,
        trace: Option<&ResolvedTrace>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let style = ui::style(cx);
        let content = if self.right_is_builder {
            Some(self.render_builder(ui, cx))
        } else {
            flow.map(|flow| self.render_inspector(flow, trace, ui, cx))
        };
        ui::island(ui, style)
            .when(style == UiStyle::Flat, |island| {
                island.border_l_1().border_color(ui.divider)
            })
            .flex()
            .flex_col()
            .children(content)
    }

    /// The inspector: of several blocks, of a group, of a block or of the whole flow.
    fn render_inspector(
        &self,
        flow: &Flow,
        trace: Option<&ResolvedTrace>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let column = div().flex_1().min_h_0().w_full().flex().flex_col();
        if self.multi_selection.len() >= 2 {
            return column
                .child(self.multi_head(ui, cx))
                .child(inspector_body(self.render_multi_select_body(flow, ui, cx)));
        }
        let zone = self
            .selected_zone
            .as_ref()
            .and_then(|id| flow.zones.iter().find(|zone| &zone.id == id));
        if let Some(zone) = zone {
            return column
                .child(self.zone_head(zone, ui, cx))
                .child(inspector_body(self.render_zone_body(zone, ui, cx)));
        }
        let shown = match (&self.selected_node, self.inspector_open) {
            (Some(node), _) => Some(node),
            (None, true) => None,
            (None, false) => self.leaving_inspector_node.as_ref(),
        };
        let Some(node) = shown.and_then(|id| flow.node(id)) else {
            return column
                .child(self.flow_head(ui, cx))
                .child(inspector_body(self.render_flow_settings(flow, ui, cx)));
        };
        let body = match self.inspector_tab {
            InspectorTab::Settings => self.render_node_settings(flow, node, ui, cx),
            InspectorTab::Data => self.render_node_data_tab(flow, node, trace, ui, cx),
        };
        column
            .child(self.node_head_row(node, trace, ui, cx))
            .child(self.inspector_tabs(ui, cx))
            .child(inspector_body(body))
    }

    fn node_head_row(
        &self,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let chosen = trace.and_then(|trace| trace.selected_agent.as_deref());
        let tile = node_tile(&node.kind, chosen, (30., 17., ui::RADIUS_SM), ui, cx);
        let about = node_kind_line(&node.kind, trace, cx);
        let id = node.id.clone();
        right_head(ui)
            .child(tile)
            .child(head_text(node.title.clone(), about, ui))
            .children(self.save_button(ui, cx))
            .child(
                ui::icon_button("inspector-more", IconName::More, ui)
                    .tooltip(ui::tooltip(tr("More actions"), None))
                    .on_click(
                        cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                            this.open_node_menu(id.clone(), event.position(), window, cx)
                        }),
                    ),
            )
            .child(self.close_button(ui, cx))
    }

    fn flow_head(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        right_head(ui)
            .child(
                plain_tile(IconName::Settings, ui)
                    .bg(UiColors::tint(ui.accent, 0.16))
                    .text_color(ui.accent_text),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_MD))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Flow settings")),
            )
            .children(self.save_button(ui, cx))
            .child(self.close_button(ui, cx))
    }

    /// Edits are saved as the block is left; the button saves them at once.
    fn save_button(&self, ui: UiColors, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.dirty.then(|| {
            ui::primary_button("inspector-save-flow", tr("Save"), true, ui)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.save_current(false, cx);
                }))
                .into_any_element()
        })
    }

    pub(in crate::ui) fn close_button(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        ui::icon_button("close-inspector", IconName::Close, ui)
            .tooltip(ui::tooltip(tr("Close"), Some("Esc".into())))
            .on_click(cx.listener(|this, _, window, cx| {
                this.close_inspector_commit(cx);
                window.focus(&this.focus_handle);
            }))
            .into_any_element()
    }

    fn inspector_tabs(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let view = cx.entity().downgrade();
        let width = self.panel_layout(cx).right_width;
        div().px(px(13.)).pb(px(8.)).child(
            self.inspector_segments
                .control(
                    "inspector-tabs",
                    usize::from(self.inspector_tab == InspectorTab::Data),
                    TABS_HEIGHT,
                    [tr("Settings"), tr("Data")].map(|label| half_segment(label, width)),
                    move |index, _, cx| {
                        let _ = view.update(cx, |this, cx| {
                            this.inspector_tab = match index {
                                0 => InspectorTab::Settings,
                                _ => InspectorTab::Data,
                            };
                            cx.notify();
                        });
                    },
                    ui,
                )
                .w_full(),
        )
    }

    /// A block's settings: what to fix, its name, and what its kind has.
    fn render_node_settings(
        &self,
        flow: &Flow,
        node: &Node,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let issues: Vec<AnyElement> = self
            .flow_issues(flow, cx)
            .iter()
            .filter(|issue| issue.node.as_ref() == Some(&node.id))
            .map(|issue| issue_notice(issue, ui))
            .collect();
        let autonomy = flow.is_full_autonomy_valid();
        let body = div()
            .when(!issues.is_empty(), |body| {
                body.child(
                    div()
                        .pb(px(12.))
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .children(issues),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(div().flex().child(insp_field(
                        tr("Block title"),
                        self.node_title_input.clone(),
                        ui,
                    )))
                    .when(!node.description.is_empty(), |title| {
                        title.child(insp_hint(node.description.clone(), ui))
                    }),
            );
        match &node.kind {
            NodeKind::Trigger(cfg) => body
                .child(self.render_trigger_inspector(cfg, ui, cx))
                .children(self.render_trigger_target_section(flow, &cfg.plugin_id, ui, cx)),
            NodeKind::Guard(_) => body.child(self.render_guard_inspector(flow, ui, cx)),
            NodeKind::QuotaRouter(_) => {
                body.child(self.render_quota_inspector(flow.private, ui, cx))
            }
            NodeKind::Agent(_) => body.child(self.render_agent_inspector(flow, ui, cx)),
            NodeKind::Approval(_) => body
                .child(self.render_approval_trust_section(flow.private, autonomy, ui, cx))
                .child(self.render_approval_fields_section(flow, ui, cx)),
            NodeKind::PluginAction(cfg) => body
                .children(self.render_action_target_section(flow, cfg, ui, cx))
                .child(self.render_plugin_action_inspector(flow, cfg, ui, cx))
                .when(cfg.write, |body| {
                    body.child(self.render_approval_trust_section(flow.private, autonomy, ui, cx))
                }),
            NodeKind::FluxOp(op) => body.child(self.render_flux_op_inspector(flow, op, ui, cx)),
        }
    }
}

fn issue_notice(issue: &FlowIssue, ui: UiColors) -> AnyElement {
    ui::notice(NoticeKind::Warning, issue.text(), ui).into_any_element()
}

/// The scrolled part of the inspector.
fn inspector_body(content: Div) -> impl IntoElement {
    div()
        .id("flows-inspector-body")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .child(content.pt(px(4.)).px(px(13.)).pb(px(18.)))
}

/// A tile with a plain icon in the head of the right island.
pub(in crate::ui) fn plain_tile(glyph: IconName, ui: UiColors) -> Div {
    div()
        .flex_none()
        .size(px(30.))
        .rounded(px(ui::RADIUS_SM))
        .bg(ui.hover)
        .flex()
        .items_center()
        .justify_center()
        .child(icon(glyph, ui.text_soft).size(px(17.)))
}

/// One of the two equal parts of the segments across the right island `width` wide.
pub(in crate::ui) fn half_segment(label: &'static str, width: f32) -> AnyElement {
    div()
        .w(px(((width - 2. * 13. - SEGMENTS_FRAME) / 2.).floor()))
        .flex()
        .justify_center()
        .child(label)
        .into_any_element()
}

/// The title of the right island over what it is about.
pub(in crate::ui) fn head_text(
    title: impl Into<SharedString>,
    about: impl Into<SharedString>,
    ui: UiColors,
) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .truncate()
                .text_size(px(theme::TEXT_MD))
                .line_height(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.into()),
        )
        .child(
            div()
                .truncate()
                .text_size(px(11.5))
                .line_height(px(15.))
                .text_color(ui.text_muted)
                .child(about.into()),
        )
}
