//! A run started by an agent: its sign on the tab, whose chat it is, and the way there.

use std::collections::HashMap;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, EntityId, Pixels, Point, Window, div, px};

use crate::base::components as ui;
use crate::base::context_menu::ContextMenu;
use crate::base::icons::{IconName, icon};
use crate::base::theme::Theme;
use crate::i18n::{tr, trf};
use crate::run::actions::OpenAgentChat;
use crate::run::api::RunPanelEvent;
use crate::run::model::tabs::RunTab;
use crate::run::ui::panel::RunPanel;

impl RunPanel {
    /// The window knows the chats: their titles, for the tooltips.
    pub(crate) fn set_chats(&mut self, chats: HashMap<EntityId, String>, cx: &mut Context<Self>) {
        if self.chats != chats {
            self.chats = chats;
            cx.notify();
        }
    }

    pub(in crate::run::ui::panel) fn render_agent_mark(
        &self,
        tab: &RunTab,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let ui = Theme::ui(cx);
        let title = self.chats.get(&tab.request.by.agent()?);
        let about = match title {
            Some(title) => trf("Started by the agent · {0}", &[title]),
            None => tr("Started by the agent").to_string(),
        };
        Some(
            div()
                .id(("run-tab-agent", tab.id as usize))
                .flex_none()
                .child(icon(IconName::Agent, ui.accent).size(px(12.)))
                .tooltip(ui::tooltip(about, None))
                .into_any_element(),
        )
    }

    /// A right click on such a tab.
    pub(in crate::run::ui::panel) fn open_agent_menu(
        &mut self,
        id: u64,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activate(id, cx);
        window.focus(&self.focus_handle);
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry(tr("Open the Agent's Chat"), OpenAgentChat)
                .icon(IconName::Chat)
        });
        self.show_menu(menu, position, window, cx);
    }

    pub(in crate::run::ui::panel) fn agent_actions(root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(cx.listener(|this, _: &OpenAgentChat, _, cx| {
            let agent = this.tabs.active().and_then(|tab| tab.request.by.agent());
            if let Some(chat) = agent {
                cx.emit(RunPanelEvent::OpenChat(chat));
            }
        }))
    }
}
