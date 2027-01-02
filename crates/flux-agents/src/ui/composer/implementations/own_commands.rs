//! The slash commands Flux runs itself.

use gpui::{Context, Window};

use crate::model::composer::{is_resume, parse_rename};
use crate::ui::composer::Composer;

impl Composer {
    /// `/resume` — the project's saved sessions in the history popup; `/rename [title]` renames any
    /// agent's session, or opens the dialog. Whether the message was one of them.
    pub(in crate::ui::composer) fn run_own_command(
        &mut self,
        body: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.agent.is_none() && self.editing.is_none() && self.preview_enhancement(body, cx) {
            return true;
        }
        let title = parse_rename(body);
        if self.agent.is_some() || title.is_none() && !is_resume(body) {
            return false;
        }
        self.editing = None;
        self.input.update(cx, |input, cx| input.set_text("", cx));
        self.close_suggestions(cx);
        match title.map(str::to_string) {
            None => window.dispatch_action(Box::new(crate::ResumeSession), cx),
            Some(title) if title.is_empty() => {
                window.dispatch_action(Box::new(crate::RenameSession), cx)
            }
            Some(title) => self
                .session
                .update(cx, |session, cx| session.rename(title, cx)),
        }
        true
    }
}
