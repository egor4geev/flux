use flux_flow::{ApprovalResolution, FlowId, NodeId};
use gpui::Context;
use gpui::prelude::*;

use crate::ui::editor::FlowsView;
use flux_base::i18n::tr;
use flux_base::prompt_input::PromptInput;

/// A draft's field grows up to this many rows, then scrolls.
const DRAFT_ROWS: usize = 8;

impl FlowsView {
    /// The right slot is taken: the Inspector, or the builder chat in its place.
    pub(in crate::ui) fn right_panel_open(&self) -> bool {
        self.inspector_open || self.builder_visible()
    }

    pub(super) fn sync_from_model(&mut self, cx: &mut Context<Self>) {
        let Some(model) = self.model(cx) else {
            return;
        };
        let (flows, approvals) = {
            let snap = model.read(cx).snapshot();
            (snap.flows.clone(), snap.pending_approvals.clone())
        };

        let selected_valid = self
            .selected_flow
            .as_ref()
            .is_some_and(|id| flows.iter().any(|f| &f.id == id));
        if !selected_valid {
            self.selected_flow = flows.first().map(|f| f.id.clone());
            self.loaded_flow = None;
            self.selected_node = None;
            self.reset_canvas_selection();
            self.inspector_open = false;
            self.highlighted_run = None;
            self.dirty = false;
            self.measured_heights.borrow_mut().clear();
            self.needs_fit = true;
        }

        if let Some(selected_id) = &self.selected_flow
            && self.loaded_flow.as_ref() != Some(selected_id)
            && let Some(flow) = flows.iter().find(|f| &f.id == selected_id)
        {
            self.load_flow_header(flow, cx);
            self.needs_fit = true;
        }

        let active_ids: Vec<String> = approvals.iter().map(|a| a.approval_id.clone()).collect();
        self.draft_edits.retain(|id, _| active_ids.contains(id));
        self.draft_initial_texts
            .retain(|id, _| active_ids.contains(id));
        for approval in &approvals {
            if approval.allow_edit && !self.draft_edits.contains_key(&approval.approval_id) {
                let text = approval.draft_text.clone();
                let input = cx.new(|cx| {
                    let mut field = PromptInput::new(tr("Draft text"), cx).max_rows(DRAFT_ROWS);
                    field.set_text(&text, cx);
                    field
                });
                let initial = input.read(cx).text();
                self.draft_initial_texts
                    .insert(approval.approval_id.clone(), initial);
                self.draft_edits.insert(approval.approval_id.clone(), input);
            }
        }
    }

    /// Sends an approval decision from either Pulse or the floating toast, honoring any inline edits
    /// while preserving original multi-line drafts when untouched.
    pub(in crate::ui) fn send_approval(&mut self, approval_id: String, cx: &mut Context<Self>) {
        let resolution = match (
            self.draft_edits
                .get(&approval_id)
                .map(|f| f.read(cx).text()),
            self.draft_initial_texts.get(&approval_id),
        ) {
            (Some(text), Some(initial)) if &text != initial => {
                ApprovalResolution::ApproveEdited { edited_text: text }
            }
            _ => ApprovalResolution::Approve,
        };
        if let Some(model) = self.model(cx) {
            model.update(cx, |m, cx| {
                m.resolve_approval(approval_id, resolution, cx);
            });
        }
    }

    pub(in crate::ui) fn select_flow(&mut self, id: FlowId, cx: &mut Context<Self>) {
        if self.selected_flow.as_ref() == Some(&id) {
            return;
        }
        if self.dirty {
            self.save_current(false, cx);
        }
        // The builder panel follows: the workflow's own chat, or its empty state.
        self.builder_show_new = false;
        self.ai_builder_error = None;
        self.selected_flow = Some(id.clone());
        self.loaded_flow = None;
        self.selected_node = None;
        self.reset_canvas_selection();
        self.inspector_open = false;
        self.highlighted_run = None;
        self.issues_open = false;
        self.reveal = None;
        self.dirty = false;
        self.autonomy_revoked_notice = false;
        self.measured_heights.borrow_mut().clear();
        self.needs_fit = true;
        if let Some(flow) = self.current_flow(cx) {
            self.load_flow_header(&flow, cx);
        }
        cx.notify();
    }

    pub(in crate::ui) fn close_inspector_commit(&mut self, cx: &mut Context<Self>) {
        if self.dirty {
            self.save_current(false, cx);
        }
        self.inspector_open = false;
        self.selected_node = None;
        self.selected_zone = None;
        self.multi_selection.clear();
        cx.notify();
    }

    pub(in crate::ui) fn select_node(
        &mut self,
        id: NodeId,
        open_inspector: bool,
        cx: &mut Context<Self>,
    ) {
        let same_node = self.selected_node.as_ref() == Some(&id);
        if self.dirty && !same_node {
            self.save_current(false, cx);
        }
        self.selected_node = Some(id.clone());
        self.multi_selection.clear();
        self.selected_zone = None;
        self.leaving_inspector_node = Some(id.clone());
        if open_inspector {
            self.inspector_open = true;
            self.reveal = Some(id.clone());
        }
        // Never wipe unsaved Inspector edits when clicking the already-selected card.
        if !(same_node && self.dirty)
            && let Some(flow) = self.current_flow(cx)
        {
            self.load_selected_node_into_inspector(&flow, &id, cx);
        }
        cx.notify();
    }

    pub(in crate::ui) fn open_flow_settings(&mut self, cx: &mut Context<Self>) {
        if self.dirty && self.selected_node.is_some() {
            self.save_current(false, cx);
        }
        self.selected_node = None;
        self.selected_zone = None;
        self.multi_selection.clear();
        self.leaving_inspector_node = None;
        self.inspector_open = true;
        if let Some(flow) = self.current_flow(cx) {
            self.load_flow_header(&flow, cx);
        }
        cx.notify();
    }

    pub(in crate::ui) fn toggle_pulse(&mut self, cx: &mut Context<Self>) {
        self.pulse_open = !self.pulse_open;
        cx.notify();
    }
}
