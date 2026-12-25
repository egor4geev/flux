use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, Window, canvas, div,
    px,
};

use crate::api::AgentConsoleEvent;
use crate::model::console::agent_counts;
use crate::ui::console::{AgentConsole, FilterAgent, FocusFilter, spinner_dot, under};
use crate::{self as agents, region_status};
use flux_base::components::{self as ui, RADIUS_MD, RADIUS_SM};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::region_guard::{self, Verdict};
use flux_base::theme::{self, Theme, UiColors};

/// "New Chat", the search and the banner keep this far from the island's edges.
const SIDE: f32 = 12.;

impl AgentConsole {
    /// The panel's name, its search, "New Folder", "Sessions" and "Hide".
    pub(in crate::ui::console) fn render_header(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let ready = self.store.read(cx).is_ready(cx);
        let place = self.sessions_button.clone();
        let was_open = Rc::new(Cell::new(false));
        let pressed = was_open.clone();
        let search_keys = ui::shortcut_in(&FocusFilter, &self.focus_handle, window, cx);
        let hide_keys = ui::shortcut_for(&agents::ToggleClaude, cx);
        div()
            .flex_none()
            .h(px(ui::metrics(cx).tab_strip))
            .pl(px(14.))
            .pr(px(8.))
            .flex()
            .items_center()
            .gap_0p5()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.foreground)
                    .child(tr("Agents")),
            )
            .when(ready, |header| {
                header
                    .child(
                        ui::toggle_button(
                            "claude-console-search",
                            IconName::Search,
                            self.search_open,
                            ui,
                        )
                        .tooltip(ui::tooltip(tr("Search Chats"), search_keys))
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| {
                                if this.search_open {
                                    this.close_search(window, cx)
                                } else {
                                    this.focus_filter(&FocusFilter, window, cx)
                                }
                            },
                        )),
                    )
                    .child(
                        ui::icon_button("claude-console-new-folder", IconName::FolderPlus, ui)
                            .tooltip(ui::tooltip(tr("New Folder"), None))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.start_new_folder(window, cx)
                            })),
                    )
            })
            .child(
                ui::icon_button("claude-console-history", IconName::History, ui)
                    .relative()
                    .child(
                        canvas(move |bounds, _, _| place.set(Some(bounds)), |_, _, _, _| {})
                            .absolute()
                            .inset_0(),
                    )
                    .tooltip(ui::tooltip(tr("All Sessions"), None))
                    // A press outside the popup closes it first: seen before that, the press on its
                    // own button only closes.
                    .capture_any_mouse_down(cx.listener(move |this, _, window, cx| {
                        pressed.set(this.sessions_open(window, cx))
                    }))
                    .on_click(move |_, window, cx| {
                        if !was_open.take() {
                            window.dispatch_action(Box::new(agents::ResumeSession), cx)
                        }
                    }),
            )
            .child(
                ui::icon_button("claude-console-hide", IconName::Minus, ui)
                    .tooltip(ui::tooltip(tr("Hide"), hide_keys))
                    .on_click(
                        cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(AgentConsoleEvent::Hide)),
                    ),
            )
    }

    /// "New Chat" across the panel, with the agents under its arrow. Without a connected agent
    /// only the arrow works: it leads to their settings.
    pub(in crate::ui::console) fn render_new_chat(
        &self,
        ready: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let metrics = ui::metrics(cx);
        let keys = ui::shortcut_for(&agents::NewSession, cx);
        let color = if ready {
            ui.foreground
        } else {
            ui.text_disabled
        };
        let plus = if ready { ui.accent } else { ui.text_disabled };
        div()
            .flex_none()
            .mx(px(SIDE))
            .mt(px(2.))
            .mb(px(metrics.row / 3.))
            .h(px(metrics.row + 6.))
            .flex()
            .rounded(px(RADIUS_SM))
            .border_1()
            .border_color(ui.divider)
            .bg(ui.editor)
            .child(
                div()
                    .id("claude-console-new")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .pl(px(11.))
                    .pr(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded_l(px(RADIUS_SM - 1.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color)
                    .child(icon(IconName::Plus, plus).size(px(15.)))
                    .child(div().flex_1().min_w_0().truncate().child(tr("New chat")))
                    .when(ready, |button| {
                        button
                            .cursor_pointer()
                            .hover(move |style| style.bg(ui.hover))
                            .active(move |style| style.bg(ui.pressed))
                            .children(keys.map(|keys| ui::keys(&keys, ui)))
                            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                                cx.emit(AgentConsoleEvent::NewSession)
                            }))
                    }),
            )
            .child(
                div()
                    .id("claude-console-new-menu")
                    .flex_none()
                    .w(px(31.))
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_r(px(RADIUS_SM - 1.))
                    .cursor_pointer()
                    .hover(move |style| style.bg(ui.hover))
                    .active(move |style| style.bg(ui.pressed))
                    .tooltip(ui::tooltip(tr("Choose Agent…"), None))
                    .child(icon(IconName::ChevronDown, ui.text_muted).size(px(13.)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.open_new_agent_menu(under(event.position), window, cx)
                        }),
                    ),
            )
    }

    /// The search under "New Chat" and, with several agents, whose sessions to show. A chosen
    /// agent keeps the row in sight: the list isn't whole.
    pub(in crate::ui::console) fn render_search(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.search_open && self.agent_filter.is_none() {
            return None;
        }
        let ui = Theme::ui(cx);
        let several = flux_base::agent_registry::all_factories(cx).len() > 1;
        Some(
            div()
                .flex_none()
                .mx(px(SIDE))
                .mb(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(div().flex_1().min_w_0().child(self.filter.clone()))
                .children(several.then(|| self.render_agent_filter(ui, cx)))
                .into_any_element(),
        )
    }

    /// Whose sessions the list shows.
    fn render_agent_filter(
        &self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let chosen = self
            .agent_filter
            .as_deref()
            .and_then(|id| flux_base::agent_registry::descriptor(id, cx));
        let (glyph, name) = match &chosen {
            Some(agent) => (
                flux_base::icons::agent_brand_icon(agent, 14., ui).into_any_element(),
                agent.name.clone(),
            ),
            None => (
                icon(IconName::Filter, ui.text_muted)
                    .size(px(14.))
                    .into_any_element(),
                tr("All agents").to_string(),
            ),
        };
        div()
            .id("agents-filter-menu")
            .flex_none()
            .h(px(28.))
            .px(px(7.))
            .flex()
            .items_center()
            .gap_1()
            .rounded(px(RADIUS_SM))
            .cursor_pointer()
            .when(chosen.is_some(), |button| button.bg(ui.accent_soft))
            .hover(move |style| style.bg(ui.hover))
            .tooltip(ui::tooltip(name, None))
            .child(glyph)
            .child(icon(IconName::ChevronDown, ui.text_muted).size(px(12.)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_filter_menu(under(event.position), window, cx)
                }),
            )
    }

    fn open_filter_menu(
        &mut self,
        position: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (counts, total) = agent_counts(self.store.read(cx), cx);
        window.focus(&self.focus_handle);
        let menu = cx.new(|cx| {
            let mut menu = ContextMenu::new(window, cx).check_entry(
                format!("{} · {total}", tr("All agents")),
                self.agent_filter.is_none(),
                FilterAgent(None),
            );
            for factory in flux_base::agent_registry::all_factories(cx) {
                let agent = factory.descriptor();
                let id = agent.id.as_str();
                let count = counts.get(id).copied().unwrap_or(0);
                menu = menu.check_entry(
                    format!("{} · {count}", agent.name),
                    self.agent_filter.as_deref() == Some(id),
                    FilterAgent(Some(id.to_string())),
                );
            }
            menu
        });
        self.show_menu(menu, position, window, cx);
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
            .mx(px(SIDE))
            .mb(px(10.))
            .py(px(9.))
            .px(px(11.))
            .flex()
            .gap(px(9.))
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
                        .gap(px(3.))
                        .child(
                            div()
                                .line_height(px(18.))
                                .text_color(ui.foreground)
                                .child(refusal.message_for(&names)),
                        )
                        .child(
                            div()
                                .id("claude-console-check-country")
                                .cursor_pointer()
                                .text_color(ui.accent_text)
                                .hover(|style| style.underline())
                                .child(tr("Check Again"))
                                .on_click(|_, _, cx| region_guard::check_again(cx)),
                        ),
                )
                .into_any_element(),
        )
    }
}
