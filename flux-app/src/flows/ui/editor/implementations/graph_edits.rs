use std::collections::HashSet;

use flux_flow::{Flow, NodeId};

use crate::flows::view::geometry::{NODE_WIDTH, Pt};

/// Enforces security invariants during Undo/Redo: never changes the live `enabled` switch and
/// never silently resurrects `FullAutonomy` without explicit re-confirmation in the safety dialog.
/// Returns `true` if any node was downgraded back to `RequireApproval`.
pub(in crate::flows::ui::editor) fn apply_undo_security_invariants(
    current: &Flow,
    restored: &mut Flow,
) -> bool {
    restored.enabled = current.enabled;
    restored.full_autonomy_confirmed = current.full_autonomy_confirmed;
    restored.full_autonomy_hash = current.full_autonomy_hash.clone();
    restored.revoke_if_autonomy_invalid()
}

/// Finds a non-overlapping world position near `base` when clicking `+ Block` or a catalog item.
pub(in crate::flows::ui::editor) fn non_overlapping_spawn_position(flow: &Flow, mut pos: Pt) -> Pt {
    for _ in 0..16 {
        let collides = flow.nodes.iter().any(|n| {
            (n.position.x - pos.x).abs() < NODE_WIDTH + 16.0 && (n.position.y - pos.y).abs() < 260.0
        });
        if !collides {
            break;
        }
        pos.y += 280.0;
    }
    pos
}

/// Remaps or prunes outgoing wires from an Agent node whenever its routing branches change so no
/// dead/unreachable branch ports remain on the canvas.
pub(in crate::flows::ui::editor) fn reconcile_agent_branch_edges(
    flow: &mut Flow,
    node_id: &NodeId,
    old_branches: &[String],
    old_default: &str,
    new_branches: &[String],
    new_default: &str,
) {
    let valid_ports: HashSet<String> = if new_branches.is_empty() {
        ["done".to_string()].into_iter().collect()
    } else {
        let mut s: HashSet<String> = new_branches.iter().cloned().collect();
        if !new_default.is_empty() {
            s.insert(new_default.to_string());
        }
        s
    };

    if old_branches.is_empty() && !new_branches.is_empty() && !new_default.is_empty() {
        for edge in &mut flow.edges {
            if &edge.from == node_id && edge.from_port == "done" {
                edge.from_port = new_default.to_string();
            }
        }
    } else if !old_branches.is_empty() && new_branches.is_empty() {
        for edge in &mut flow.edges {
            if &edge.from == node_id && edge.from_port == old_default {
                edge.from_port = "done".to_string();
            }
        }
    }

    let mut seen_out: HashSet<(String, NodeId)> = HashSet::new();
    flow.edges.retain(|edge| {
        if &edge.from != node_id {
            return true;
        }
        valid_ports.contains(&edge.from_port)
            && seen_out.insert((edge.from_port.clone(), edge.to.clone()))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::templates::TemplateKind;
    use flux_flow::{ApprovalMode, NodeKind};

    #[test]
    fn undo_preserves_enabled_and_never_resurrects_autonomy() {
        let mut current = crate::flows::templates::create_template_flow(
            TemplateKind::TelegramResponder,
            &[],
            None,
            &[],
        );
        let mut past_snapshot = current.clone();
        past_snapshot.enabled = true;
        for node in &mut past_snapshot.nodes {
            if let NodeKind::Approval(cfg) = &mut node.kind {
                cfg.mode = ApprovalMode::FullAutonomy;
            }
        }
        past_snapshot.confirm_full_autonomy();

        // Current flow has been disabled and autonomy revoked: Undo must NEVER undo either!
        current.enabled = false;
        current.revoke_full_autonomy();

        let downgraded = apply_undo_security_invariants(&current, &mut past_snapshot);
        assert!(downgraded);
        assert!(!past_snapshot.enabled);
        assert!(!past_snapshot.full_autonomy_confirmed);
        assert!(past_snapshot.nodes.iter().all(|n| match &n.kind {
            NodeKind::Approval(cfg) => cfg.mode == ApprovalMode::RequireApproval,
            NodeKind::PluginAction(cfg) => cfg.approval == ApprovalMode::RequireApproval,
            _ => true,
        }));
    }

    #[test]
    fn reconcile_agent_branch_edges_remaps_and_prunes_dead_wires() {
        let mut flow = crate::flows::templates::create_template_flow(
            TemplateKind::TelegramResponder,
            &[],
            None,
            &[],
        );
        let agent_id = NodeId::from("agent");
        let approval_id = NodeId::from("approval");
        // Switching from unbranched ("done") to ["reply", "ignore"] (default "reply") remaps "done".
        reconcile_agent_branch_edges(
            &mut flow,
            &agent_id,
            &[],
            "done",
            &["reply".into(), "ignore".into()],
            "reply",
        );
        assert!(
            flow.edges
                .iter()
                .any(|e| { e.from == agent_id && e.from_port == "reply" && e.to == approval_id })
        );
        assert!(
            !flow
                .edges
                .iter()
                .any(|e| e.from == agent_id && e.from_port == "done")
        );

        // Removing "reply" prunes the dead edge leaving zero unreachable wires.
        reconcile_agent_branch_edges(
            &mut flow,
            &agent_id,
            &["reply".into(), "ignore".into()],
            "reply",
            &["ignore".into()],
            "ignore",
        );
        assert!(
            !flow
                .edges
                .iter()
                .any(|e| e.from == agent_id && e.from_port == "reply")
        );
    }

    #[test]
    fn non_overlapping_spawn_position_nudges_away_from_existing_sibling() {
        let flow = crate::flows::templates::create_template_flow(
            TemplateKind::TelegramResponder,
            &[],
            None,
            &[],
        );
        let existing = flow.nodes[1].position;
        let placed = non_overlapping_spawn_position(&flow, Pt::new(existing.x, existing.y));
        assert!((placed.y - existing.y).abs() >= 180.0);
    }
}
