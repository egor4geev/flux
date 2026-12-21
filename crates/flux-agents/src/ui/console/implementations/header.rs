use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, div, px};

use crate::api::AgentConsoleEvent;
use crate::model::console::agent_counts;
use crate::ui::console::implementations::agent_console::{HEADER_HEIGHT, ROW_INSET, ROW_PADDING};
use crate::ui::console::{AgentConsole, FilterAgent, spinner_dot, under};
use crate::{self as agents, region_status};
use flux_base::components::{self as ui, RADIUS_MD, RADIUS_SM};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::region_guard::{self, Verdict};
use flux_base::theme::{self, Theme, UiColors};

impl AgentConsole {
    fn render_new_split_button(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let new_keys = ui::shortcut_for(&agents::NewSession, cx);
        div()
            .flex_none()
            .h(px(26.))
            .rounded(px(RADIUS_SM))
            .bg(ui.accent_soft)
            .border_1()
            .border_color(UiColors::tint(ui.accent, 0.3))
            .flex()
            .items_center()
            .overflow_hidden()
            .child(
                div()
                    .id("claude-console-new")
                    .h_full()
                    .px(px(7.))
                    .flex()
                    .items_center()
                    .gap_1()
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .hover(move |s| s.bg(UiColors::tint(ui.accent, 0.22)))
                    .text_size(px(theme::TEXT_SM))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.foreground)
                    .tooltip(ui::tooltip(tr("New Session"), new_keys))
                    .child(icon(IconName::Plus, ui.accent_text).size(px(12.)))
                    .child(tr("New"))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                        cx.emit(AgentConsoleEvent::NewSession)
                    })),
            )
            .child(
                div()
                    .w(px(1.))
                    .h(px(14.))
                    .bg(UiColors::tint(ui.accent, 0.28)),
            )
            .child(
                div()
                    .id("claude-console-new-menu")
                    .h_full()
                    .px(px(4.))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .hover(move |s| s.bg(UiColors::tint(ui.accent, 0.22)))
                    .tooltip(ui::tooltip(tr("Choose Agent…"), None))
                    .child(icon(IconName::ChevronDown, ui.text_muted).size(px(11.)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.open_new_agent_menu(under(event.position), window, cx)
                        }),
                    ),
            )
            .into_any_element()
    }

    pub(in crate::ui::console) fn render_header(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let ready = self.store.read(cx).is_ready(cx);
        let split_new = ready.then(|| self.render_new_split_button(ui, cx));
        let new_folder =
            ready.then(|| {
                ui::icon_button("claude-console-new-folder", IconName::FolderPlus, ui)
                    .tooltip(ui::tooltip(tr("New Folder"), None))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.start_new_folder(window, cx)
                    }))
            });
        div()
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .pl(px(ROW_INSET + ROW_PADDING - 4.))
            .pr(px(ROW_INSET))
            .flex()
            .items_center()
            .gap_1()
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
                            .text_size(px(theme::TEXT_MD))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui.foreground)
                            .child(tr("Agents")),
                    ),
            )
            .children(split_new)
            .children(new_folder)
            .child(
                ui::icon_button("claude-console-history", IconName::History, ui)
                    .tooltip(ui::tooltip(tr("Resume Session…"), None))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(agents::ResumeSession), cx)
                    }),
            )
    }

    /// One filter below the header, with the current agent and session count.
    pub(in crate::ui::console) fn render_agent_filters(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let factories = flux_base::agent_registry::all_factories(cx);
        if factories.len() <= 1 {
            return None;
        }
        let ui = Theme::ui(cx);
        let store = self.store.read(cx);
        let (counts, total) = agent_counts(store, cx);

        let selected = factories
            .iter()
            .find(|factory| self.agent_filter.as_deref() == Some(factory.descriptor().id.as_str()));
        let (glyph, name, count) = selected.map_or_else(
            || {
                (
                    icon(IconName::Filter, ui.text_muted)
                        .size(px(13.))
                        .into_any_element(),
                    tr("All agents").to_string(),
                    total,
                )
            },
            |factory| {
                let desc = factory.descriptor();
                (
                    flux_base::icons::agent_brand_icon(desc, 13., ui).into_any_element(),
                    desc.name.clone(),
                    counts.get(desc.id.as_str()).copied().unwrap_or(0),
                )
            },
        );

        Some(
            div()
                .flex()
                .px(px(ROW_INSET + 4.))
                .pb(px(6.))
                .child(
                    ui::text_button("agents-filter-menu", "", false, ui)
                        .gap_1p5()
                        .child(glyph)
                        .child(name)
                        .child(div().text_color(ui.dim).child(count.to_string()))
                        .child(icon(IconName::ChevronDown, ui.text_muted).size(px(12.)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                cx.stop_propagation();
                                window.focus(&this.focus_handle);
                                let menu = cx.new(|cx| {
                                    let mut menu = ContextMenu::new(window, cx).entry_with_icon(
                                        format!("{} · {total}", tr("All agents")),
                                        IconName::Filter,
                                        ui.text_muted,
                                        FilterAgent(None),
                                    );
                                    for factory in &factories {
                                        let desc = factory.descriptor();
                                        let id = desc.id.as_str();
                                        let count = counts.get(id).copied().unwrap_or(0);
                                        menu = menu.entry_with_icon(
                                            format!("{} · {count}", desc.name),
                                            flux_base::icons::agent_icon_name(&desc.icon),
                                            flux_base::icons::agent_brand_color(desc, ui),
                                            FilterAgent(Some(id.to_string())),
                                        );
                                    }
                                    menu
                                });
                                this.show_menu(menu, under(event.position), window, cx);
                            }),
                        ),
                )
                .into_any_element(),
        )
    }

    /// Over the list while an enabled agent (or the filtered agent) is blocked: why, and Check
    /// Again; asked again after a block — that Flux is checking.
    pub(in crate::ui::console) fn render_region_banner(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let ui = Theme::ui(cx);
        let factories: Vec<_> = flux_base::agent_registry::enabled_factories(cx)
            .into_iter()
            .filter(|f| {
                self.agent_filter
                    .as_deref()
                    .is_none_or(|id| f.descriptor().id.as_str() == id)
            })
            .collect();
        let any_checking = factories.iter().any(|f| {
            region_guard::verdict_for(f.descriptor().id.as_str(), cx) == Verdict::Checking
        });
        let blocked: Vec<(String, Verdict, region_guard::Refusal)> = factories
            .iter()
            .filter_map(|f| {
                let desc = f.descriptor();
                let verdict = region_guard::verdict_for(desc.id.as_str(), cx);
                let refusal = verdict.refusal()?;
                Some((desc.name.clone(), verdict, refusal))
            })
            .collect();
        let banner = div()
            .flex_none()
            .mx(px(ROW_INSET))
            .mt_0p5()
            .mb_1()
            .py(px(10.))
            .px(px(ROW_PADDING))
            .flex()
            .gap(px(10.))
            .rounded(px(RADIUS_MD))
            .border_1()
            .text_size(px(theme::TEXT_SM));
        if any_checking && blocked.is_empty() && self.region_blocked {
            return Some(
                banner
                    .items_center()
                    .border_color(ui.island_border)
                    .bg(ui.input_background)
                    .text_color(ui.text_muted)
                    .child(spinner_dot(ui))
                    .child(tr("Checking the country…"))
                    .into_any_element(),
            );
        }
        let (_, verdict, refusal) = blocked.first()?;
        let names = blocked
            .iter()
            .map(|(name, _, _)| name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let mark = region_status::mark(verdict, 15., "claude-console-banner-pulse", ui);
        Some(
            banner
                .border_color(UiColors::tint(ui.error, 0.32))
                .bg(UiColors::tint(ui.error, 0.09))
                .child(
                    div()
                        .flex_none()
                        .h(px(18.))
                        .flex()
                        .items_center()
                        .children(mark),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(px(10.))
                        .child(
                            div()
                                .line_height(px(18.))
                                .text_color(ui.foreground)
                                .child(refusal.message_for(&names)),
                        )
                        .child(
                            ui::text_button(
                                "claude-console-check-country",
                                tr("Check Again"),
                                false,
                                ui,
                            )
                            .on_click(|_, _, cx| region_guard::check_again(cx)),
                        ),
                )
                .into_any_element(),
        )
    }
}
