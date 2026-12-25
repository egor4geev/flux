use flux_flow::Flow;
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, div, px};

use crate::ui::editor::{FlowsView, LeftTab};
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::settings::UiStyle;
use flux_base::theme::{self, UiColors};

impl FlowsView {
    /// The mark of the agent that builds: of the open chat's, even after the default changed.
    pub(in crate::ui) fn builder_icon(&self, size: f32, ui: UiColors, cx: &App) -> AnyElement {
        match self.builder_factory_shown(cx) {
            Some(factory) => flux_base::icons::agent_brand_icon(factory.descriptor(), size, ui),
            None => icon(IconName::Sparkle, ui.accent_text)
                .size(px(size))
                .into_any_element(),
        }
    }

    /// The left island: the flows or the blocks, and the agents' limits under them.
    pub(in crate::ui) fn render_left_island(
        &self,
        flow: Option<&Flow>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let style = ui::style(cx);
        let view = cx.entity().downgrade();
        let tab = usize::from(self.left_tab == LeftTab::Blocks);
        let label = |text: &'static str| {
            div()
                .px(px(9.))
                .text_size(px(theme::TEXT_SM + 0.5))
                .child(text)
                .into_any_element()
        };
        let segments = self.left_segments.control(
            "flows-left-tab",
            tab,
            24.,
            [label(tr("Automations")), label(tr("Blocks"))],
            move |index, _, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.left_tab = if index == 1 {
                        LeftTab::Blocks
                    } else {
                        LeftTab::Flows
                    };
                    cx.notify();
                });
            },
            ui,
        );
        ui::island(ui, style)
            .when(style == UiStyle::Flat, |island| {
                island.border_r_1().border_color(ui.divider)
            })
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .h(px(ui::metrics(cx).tab_strip))
                    .pl(px(8.))
                    .pr(px(7.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(segments)
                    .child(
                        ui::icon_button("collapse-left-menu", IconName::Sidebar, ui)
                            .tooltip(ui::tooltip(tr("Collapse the list"), None))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.left_menu_open = false;
                                cx.notify();
                            })),
                    ),
            )
            .child(match self.left_tab {
                LeftTab::Flows => self.render_flows_list(ui, cx).into_any_element(),
                LeftTab::Blocks => self.render_blocks_catalog(ui, cx).into_any_element(),
            })
            .child(self.render_agent_limits(flow, ui, cx))
    }
}
