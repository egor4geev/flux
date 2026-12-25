use flux_flow::{ApprovalMode, Flow, FlowId};
use gpui::Context;

use crate::ui::editor::{FlowsView, apply_undo_security_invariants};

impl FlowsView {
    pub(in crate::ui) fn can_undo(&self) -> bool {
        if self.dirty {
            return true;
        }
        self.selected_flow
            .as_ref()
            .and_then(|id| self.undo_histories.get(id))
            .is_some_and(|h| !h.past.is_empty())
    }

    pub(in crate::ui) fn can_redo(&self) -> bool {
        if self.dirty {
            return false;
        }
        self.selected_flow
            .as_ref()
            .and_then(|id| self.undo_histories.get(id))
            .is_some_and(|h| !h.future.is_empty())
    }

    pub(super) fn push_undo_snapshot(&mut self, flow_id: FlowId, before: Flow) {
        self.undo_histories.entry(flow_id).or_default().push(before);
    }

    /// Commits an atomic structural edit to the active flow with Undo tracking and autonomy checks.
    pub(in crate::ui) fn mutate_current_flow(
        &mut self,
        cx: &mut Context<Self>,
        mutator: impl FnOnce(&mut Flow) -> bool,
    ) -> bool {
        if self.dirty {
            self.save_current(false, cx);
        }
        let Some(model) = self.model(cx) else {
            return false;
        };
        let Some(before) = self.current_flow(cx) else {
            return false;
        };
        let mut updated = before.clone();
        if !mutator(&mut updated) || updated == before {
            return false;
        }
        if updated.revoke_if_autonomy_invalid() {
            self.form_approval_mode = ApprovalMode::RequireApproval;
            self.autonomy_revoked_notice = true;
        }
        let flow_id = updated.id.clone();
        self.push_undo_snapshot(flow_id, before);
        model.update(cx, |m, cx| m.save_flow(updated.clone(), cx));
        if let Some(nid) = self.selected_node.clone() {
            if updated.node(&nid).is_some() {
                self.load_selected_node_into_inspector(&updated, &nid, cx);
            } else {
                self.selected_node = None;
                self.inspector_open = false;
            }
        }
        self.prune_canvas_selection(&updated, cx);
        cx.notify();
        true
    }

    pub(in crate::ui) fn undo(&mut self, cx: &mut Context<Self>) {
        let Some(flow_id) = self.selected_flow.clone() else {
            return;
        };
        let Some(model) = self.model(cx) else {
            return;
        };
        let Some(current) = self.current_flow(cx) else {
            return;
        };
        // If there are uncommitted Inspector edits, undo reverts them first (pushing the dirty
        // preview onto redo so ⇧⌘Z restores them cleanly).
        if self.dirty {
            let preview = self.build_updated_flow(&current, cx);
            self.undo_histories
                .entry(flow_id)
                .or_default()
                .future
                .push(preview);
            self.dirty = false;
            self.reload_inspector_from_flow(&current, cx);
            cx.notify();
            return;
        }
        let Some(prev) = self
            .undo_histories
            .get_mut(&flow_id)
            .and_then(|h| h.past.pop())
        else {
            return;
        };
        self.undo_histories
            .entry(flow_id)
            .or_default()
            .future
            .push(current.clone());
        let mut restored = prev;
        if apply_undo_security_invariants(&current, &mut restored) {
            self.autonomy_revoked_notice = true;
            self.form_approval_mode = ApprovalMode::RequireApproval;
        }
        model.update(cx, |m, cx| m.save_flow(restored.clone(), cx));
        self.measured_heights.borrow_mut().clear();
        self.reload_inspector_from_flow(&restored, cx);
        cx.notify();
    }

    pub(in crate::ui) fn redo(&mut self, cx: &mut Context<Self>) {
        if self.dirty {
            return;
        }
        let Some(flow_id) = self.selected_flow.clone() else {
            return;
        };
        let Some(model) = self.model(cx) else {
            return;
        };
        let Some(current) = self.current_flow(cx) else {
            return;
        };
        let Some(next) = self
            .undo_histories
            .get_mut(&flow_id)
            .and_then(|h| h.future.pop())
        else {
            return;
        };
        self.undo_histories
            .entry(flow_id)
            .or_default()
            .past
            .push(current.clone());
        let mut restored = next;
        if apply_undo_security_invariants(&current, &mut restored) {
            self.autonomy_revoked_notice = true;
            self.form_approval_mode = ApprovalMode::RequireApproval;
        }
        model.update(cx, |m, cx| m.save_flow(restored.clone(), cx));
        self.measured_heights.borrow_mut().clear();
        self.reload_inspector_from_flow(&restored, cx);
        cx.notify();
    }

    pub(super) fn reload_inspector_from_flow(&mut self, flow: &Flow, cx: &mut Context<Self>) {
        self.loading_form = true;
        self.name_input
            .update(cx, |inp, cx| inp.set_text(&flow.name, cx));
        self.form_approval_mode = if flow.is_full_autonomy_valid() {
            ApprovalMode::FullAutonomy
        } else {
            ApprovalMode::RequireApproval
        };
        self.loading_form = false;
        if let Some(nid) = self.selected_node.clone() {
            if flow.node(&nid).is_some() {
                self.load_selected_node_into_inspector(flow, &nid, cx);
            } else {
                self.selected_node = None;
                self.inspector_open = false;
            }
        }
        self.prune_canvas_selection(flow, cx);
        self.dirty = false;
    }
}
