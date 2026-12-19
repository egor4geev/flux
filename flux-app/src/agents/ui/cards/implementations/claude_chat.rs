use gpui::{Context, Window};

use crate::agents::chat::ClaudeChat;
use crate::agents::model::cards::task_call;

impl ClaudeChat {
    /// A row of "In the background" (part 10.5): an agent's conversation on the chat's place, a
    /// command's card in the conversation. The CLI names the task's call right after it lists the
    /// task; until then the click does nothing.
    pub(crate) fn show_background_task(
        &mut self,
        task_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let call = {
            let model = self.session().read(cx).model();
            task_call(model, &model.entries, task_id)
        };
        match call {
            Some((entry, true)) => self.open_agent(entry, window, cx),
            Some((entry, false)) => self.reveal_activity(entry, window, cx),
            None => {}
        }
    }
}
