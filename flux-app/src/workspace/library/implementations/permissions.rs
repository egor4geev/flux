use crate::{
    base::{
        components as ui,
        theme::{self, Theme},
    },
    i18n::tr,
    workspace::{Workspace, library::PageAccess},
};
use flux_board::{AccessDecision, Placement};
use flux_web::{Command, NativePage};
use gpui::{AnyElement, ClickEvent, Context, Div, div, prelude::*, px, relative};
use std::time::{Duration, Instant};

fn reply(page: &NativePage, id: u32, body: Option<&str>) {
    let _ = page.send(Command::FetchResult { id, body });
}

impl Workspace {
    pub(in crate::workspace) fn reconcile_network(&mut self, cx: &mut Context<Self>) {
        let Some(live) = self.live_board.as_mut() else {
            return;
        };
        if !live.access.expanded {
            return;
        }
        let Some(session) = live.session.upgrade() else {
            self.close_board(cx);
            return;
        };
        let deck = session.read(cx).board_deck();
        if deck
            .current()
            .is_none_or(|b| b.id() != live.id || b.document().html() != live.document.html())
        {
            self.close_board(cx);
        } else if matches!(deck.placement(), Placement::Hidden | Placement::Thumbnail) {
            live.access.expanded = false;
            live.access.shown = None;
        }
    }

    fn network(&self) -> Option<&PageAccess> {
        if self.library.open() {
            return self.library.page.as_ref().map(|p| &p.access);
        }
        self.live_board.as_ref().map(|p| &p.access)
    }
    fn network_mut(&mut self) -> Option<(&mut PageAccess, &NativePage)> {
        if self.library.open() {
            return self.library.page.as_mut().map(|p| (&mut p.access, &p.page));
        }
        self.live_board.as_mut().map(|p| (&mut p.access, &p.page))
    }
    pub(in crate::workspace) fn network_open(&self) -> bool {
        self.network().is_some_and(|p| p.expanded)
    }

    pub(in crate::workspace) fn request_network(
        &mut self,
        id: u32,
        url: String,
        cx: &mut Context<Self>,
    ) {
        let Some((state, page)) = self.network_mut() else {
            return;
        };
        if state.request.is_some() || state.expanded {
            return reply(page, id, None);
        }
        let allowed = state.gate.permits(&url);
        let Some((token, _)) = state.gate.request(&url) else {
            return reply(page, id, None);
        };
        state.request = Some((token, id));
        if allowed {
            self.answer_network(token, AccessDecision::Once, cx);
        } else {
            cx.notify()
        }
    }

    fn answer_network(&mut self, token: u64, choice: AccessDecision, cx: &mut Context<Self>) {
        let Some((state, page)) = self.network_mut() else {
            return;
        };
        let Some((key, id)) = state.request else {
            return;
        };
        if key != token || state.gate.pending().map(|p| p.0) != Some(token) {
            return;
        }
        if !state
            .gate
            .pending()
            .is_some_and(|(_, url)| state.gate.permits(url))
            && state
                .shown
                .is_none_or(|t| t.elapsed() < Duration::from_millis(450))
            && choice != AccessDecision::Deny
        {
            return;
        }
        state.expanded = false;
        state.shown = None;
        let Some(get) = state.gate.authorize(token, choice) else {
            state.request = None;
            reply(page, id, None);
            self.refresh_network_snapshot(cx);
            cx.notify();
            return;
        };
        let task = cx.background_executor().spawn(async move { get.read() });
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            let _ = weak.update(cx, |ws, cx| {
                if let Some((state, page)) = ws.network_mut()
                    && state.request == Some((token, id))
                {
                    state.request = None;
                    reply(page, id, result.as_deref());
                    ws.refresh_network_snapshot(cx);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify()
    }

    fn toggle_network(&mut self, cx: &mut Context<Self>) {
        if let Some((state, _)) = self.network_mut() {
            state.expanded = !state.expanded;
            state.shown = state.expanded.then(Instant::now);
            cx.notify();
        }
    }

    pub(in crate::workspace) fn network_controls(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let state = self.network()?;
        if !state.expanded {
            return None;
        }
        let pending = state.gate.pending();
        let colors = Theme::ui(cx);
        let mut content = div()
            .id("network-addresses")
            .overflow_y_scroll()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3();
        if let Some((token, url)) = pending {
            content = content
                .child(address(url))
                .child(self.network_choices(token, cx));
        }
        for (index, url) in state.gate.addresses().enumerate() {
            let address_text = url.to_owned();
            content = content.child(address(url)).child(div().flex().child(
                ui::text_button(("revoke-access", index), tr("Revoke"), false, colors).on_click(
                    cx.listener(move |ws, _: &ClickEvent, _, cx| {
                        if let Some((state, page)) = ws.network_mut() {
                            state.gate.revoke(&address_text);
                            if state.gate.pending().is_none()
                                && let Some((_, id)) = state.request.take()
                            {
                                reply(page, id, None);
                            }
                            state.expanded = state.gate.addresses().next().is_some()
                                || state.gate.pending().is_some();
                            cx.notify();
                        }
                    }),
                ),
            ));
        }
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    ui::popover(colors)
                        .w(px(474.))
                        .max_w(relative(0.95))
                        .max_h(relative(0.85))
                        .flex()
                        .flex_col()
                        .p_4()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(tr("Board permissions"))
                                .child(
                                    ui::text_button("close-network", tr("Close"), false, colors)
                                        .on_click(cx.listener(|ws, _: &ClickEvent, _, cx| {
                                            ws.toggle_network(cx)
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .text_color(colors.text_muted)
                                .child(tr("Only the exact URL below can be read. HTTPS GET, no cookies. Access expires when the page closes.")),
                        )
                        .child(content),
                )
                .into_any_element(),
        )
    }

    pub(in crate::workspace) fn network_badge(
        &self,
        compact: bool,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let state = self.network()?;
        let pending = state.gate.pending();
        if pending.is_none() && state.gate.addresses().next().is_none() {
            return None;
        }
        if !self.library.open() {
            let live = self.live_board.as_ref()?;
            let session = live.session.upgrade()?;
            let deck = session.read(cx).board_deck();
            if deck.current()?.id() != live.id
                || matches!(deck.placement(), Placement::Hidden | Placement::Thumbnail)
            {
                return None;
            }
        }

        use crate::base::icons::IconName;
        let colors = Theme::ui(cx);
        let label = if pending.is_some() {
            tr("Review network request")
        } else {
            tr("Board permissions")
        };
        let button = if compact {
            ui::icon_button("page-network", IconName::Globe, colors)
                .when(pending.is_some(), |b| b.bg(colors.list_selected))
                .tooltip(ui::tooltip(label, None))
        } else {
            ui::text_button("page-network", label, false, colors)
        };
        Some(
            button
                .on_click(cx.listener(|ws, _: &ClickEvent, _, cx| ws.toggle_network(cx)))
                .into_any_element(),
        )
    }
    fn network_choices(&self, token: u64, cx: &Context<Self>) -> Div {
        let colors = Theme::ui(cx);
        let buttons = [
            ("deny", tr("Deny"), AccessDecision::Deny),
            ("once", tr("Allow once"), AccessDecision::Once),
            ("grant", tr("For this board"), AccessDecision::ForBoard),
        ];
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .flex_none()
            .children(buttons.into_iter().map(|(key, label, choice)| {
                ui::text_button(key, label, false, colors).on_click(cx.listener(
                    move |ws, _: &ClickEvent, _, cx| ws.answer_network(token, choice, cx),
                ))
            }))
    }
}

// Canonical URLs are ASCII. Hard breaks keep the full query visible, even without spaces.
fn address(url: &str) -> Div {
    if url.len() <= 48 {
        return div()
            .flex_none()
            .text_size(px(theme::TEXT_SM))
            .child(url.to_string());
    }
    let lines = url
        .as_bytes()
        .chunks(28)
        .map(String::from_utf8_lossy)
        .collect::<Vec<_>>()
        .join("\n");
    div().flex_none().text_size(px(theme::TEXT_SM)).child(lines)
}
