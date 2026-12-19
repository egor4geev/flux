use std::sync::Arc;

use flux_flow::FlowId;
use gpui::{App, AppContext as _};

use crate::flows::ui::builder_chat::BuilderChat;

impl BuilderChat {
    /// The workflow this chat builds, when it has one.
    pub fn flow_id(&self) -> Option<FlowId> {
        self.link.borrow().flow_id.clone()
    }

    /// Ends the chat: the process stops; its saved conversation (in the scratch folder) goes.
    pub fn end(self, cx: &mut App) {
        let session = self.session.clone();
        let (factory, settings, cwd, id) = {
            let s = session.read(cx);
            (
                Arc::clone(s.factory()),
                crate::base::agent_registry::agent_settings(s.agent_id().as_str(), cx),
                s.model().info.cwd.clone(),
                s.cli_id().map(str::to_string),
            )
        };
        session.update(cx, |s, _| s.shutdown());
        if let Some(id) = id {
            cx.background_spawn(async move {
                let _ = factory.delete_session(&settings, &cwd, &id);
            })
            .detach();
        }
    }
}
