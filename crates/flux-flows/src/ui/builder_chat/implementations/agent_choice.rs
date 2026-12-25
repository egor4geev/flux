use std::sync::Arc;

use flux_agent::AgentFactory;
use gpui::prelude::*;
use gpui::{App, Context, Div, Focusable, Pixels, Point, Stateful, Window};

use crate::ui::builder_chat::{ChooseBuilderAgent, builder_factory};
use crate::ui::editor::FlowsView;
use flux_base::context_menu::ContextMenu;
use flux_base::icons::agent_brand_color;
use flux_base::theme::Theme;

impl FlowsView {
    /// The agent of the open builder chat, even after the default changed; without a chat — the
    /// one the next chat is with.
    pub(in crate::ui) fn builder_factory_shown(&self, cx: &App) -> Option<Arc<dyn AgentFactory>> {
        self.visible_builder()
            .map(|chat| chat.session.read(cx).factory().clone())
            .or_else(|| builder_factory(self.builder_agent.as_deref(), cx))
    }

    /// Whether there is anyone to choose from: a chat's agent stays its own.
    pub(in crate::ui) fn builder_agent_can_change(&self, cx: &App) -> bool {
        self.visible_builder().is_none()
            && flux_base::agent_registry::enabled_factories(cx).len() > 1
    }

    /// The agents that are on, under «Build with Claude ▾».
    pub(in crate::ui) fn open_builder_agent_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ui = Theme::ui(cx);
        let factories = flux_base::agent_registry::enabled_factories(cx);
        window.focus(&self.focus_handle);
        let menu = cx.new(|cx| {
            factories
                .iter()
                .fold(ContextMenu::new(window, cx), |menu, factory| {
                    let about = factory.descriptor();
                    let id = about.id.as_str().to_string();
                    menu.entry_with_icon(
                        about.name.clone(),
                        flux_base::icons::IconName::Agent,
                        agent_brand_color(about, ui),
                        ChooseBuilderAgent(id),
                    )
                })
        });
        self.show_canvas_menu(menu, position, window, cx);
    }

    /// The agent chosen in that menu.
    pub(in crate::ui) fn builder_agent_actions(
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        root.on_action(
            cx.listener(|this, choice: &ChooseBuilderAgent, window, cx| {
                this.builder_agent = Some(choice.0.clone());
                if this.builder_visible() {
                    window.focus(&this.ai_builder_input.focus_handle(cx));
                }
                cx.notify();
            }),
        )
    }
}
