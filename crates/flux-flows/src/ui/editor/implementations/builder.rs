use gpui::{Context, Focusable, Window};

use crate::ui::editor::FlowsView;
use crate::view::ai_builder::AiBuilderMode;
use flux_base::i18n::tr;

impl FlowsView {
    // --- AI Workflow Builder ("Build with Claude / Gemini") ---

    /// Opens the builder panel: the selected workflow's chat, or the empty state with the
    /// examples. The Inspector makes way (its edits are kept).
    pub(in crate::ui) fn open_ai_builder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.picker_open = false;
        self.picker_insert_edge = None;
        if self.inspector_open {
            self.close_inspector_commit(cx);
        }
        self.ai_builder_error = None;
        self.ai_builder_open = true;
        self.needs_fit |= self.auto_fit;
        if let Some(builder) = self.visible_builder() {
            builder.chat.read(cx).focus_composer(window, cx);
        } else {
            let has_nodes = self.current_flow(cx).is_some_and(|f| !f.nodes.is_empty());
            self.ai_builder_mode = if has_nodes {
                AiBuilderMode::EditCurrent
            } else {
                AiBuilderMode::CreateNew
            };
            let handle = self.ai_builder_input.focus_handle(cx);
            window.focus(&handle);
        }
        cx.notify();
    }

    /// Hides the builder panel; its chat goes on and comes back with it.
    pub(in crate::ui) fn close_ai_builder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ai_builder_open {
            return;
        }
        self.ai_builder_open = false;
        self.ai_builder_error = None;
        self.step_chat = None;
        window.focus(&self.focus_handle);
        cx.notify();
    }

    /// The empty state's «Build workflow»: a chat starts with the request as its first message.
    pub(in crate::ui) fn submit_ai_builder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.visible_builder().is_some() {
            return;
        }
        let instruction = self.ai_builder_input.read(cx).text().trim().to_string();
        if instruction.is_empty() {
            self.ai_builder_error =
                Some(tr("Describe what you want to automate first.").to_string());
            cx.notify();
            return;
        }
        if self.dirty {
            self.save_current(false, cx);
        }
        self.ai_builder_error = None;
        let mode = self.ai_builder_mode;
        // In an update of its own: the session looks up the window's plugins, which an update
        // of the window (a scenario step) would hold.
        cx.spawn_in(window, async move |this, cx| {
            this.update_in(cx, |this, window, cx| {
                this.start_builder_chat(instruction, mode, window, cx)
            })
            .ok();
        })
        .detach();
    }
}
