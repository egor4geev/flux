use flux_flow::{EdgeId, FlowId, NodeId, NodeKind};
use gpui::{Context, Window};

use crate::service::{self};
use crate::templates::{TemplateKind, create_template_flow};
use crate::ui::editor::{FlowsView, InspectorTab, LeftTab};
use crate::view::geometry::Pt;

impl FlowsView {
    // --- Scenario helpers ---

    /// Scenario helper: creates a built-in template flow and optionally enables it.
    pub fn scenario_create_template(
        &mut self,
        kind: TemplateKind,
        enable: bool,
        cx: &mut Context<Self>,
    ) -> Option<FlowId> {
        let model = service::global(cx)?;
        let existing: Vec<FlowId> = model
            .read(cx)
            .snapshot()
            .flows
            .iter()
            .map(|f| f.id.clone())
            .collect();
        let agent_ids: Vec<String> = flux_base::agent_registry::enabled_factories(cx)
            .into_iter()
            .map(|f| f.descriptor().id.as_str().to_string())
            .collect();
        let mut flow = create_template_flow(kind, &existing, self.project_root.clone(), &agent_ids);
        flow.enabled = enable;
        let id = flow.id.clone();
        self.selected_flow = Some(id.clone());
        self.loaded_flow = None;
        self.selected_node = None;
        self.reset_canvas_selection();
        self.inspector_open = false;
        self.highlighted_run = None;
        self.dirty = false;
        self.autonomy_revoked_notice = false;
        self.measured_heights.borrow_mut().clear();
        self.needs_fit = true;
        model.update(cx, |m, cx| m.save_flow(flow, cx));
        cx.notify();
        Some(id)
    }

    /// Scenario helper: creates a Telegram responder bound to a synthetic hidden chat (`hidden:demo`)
    /// so headless scenarios can verify private inspector hints and Pulse hidden-chat indicators.
    pub fn scenario_create_private_telegram(
        &mut self,
        enable: bool,
        cx: &mut Context<Self>,
    ) -> Option<FlowId> {
        let model = service::global(cx)?;
        let existing: Vec<FlowId> = model
            .read(cx)
            .snapshot()
            .flows
            .iter()
            .map(|f| f.id.clone())
            .collect();
        let agent_ids: Vec<String> = flux_base::agent_registry::enabled_factories(cx)
            .into_iter()
            .map(|f| f.descriptor().id.as_str().to_string())
            .collect();
        let mut flow = create_template_flow(
            TemplateKind::TelegramResponder,
            &existing,
            self.project_root.clone(),
            &agent_ids,
        );
        flow.enabled = enable;
        for node in &mut flow.nodes {
            if let NodeKind::Trigger(cfg) = &mut node.kind {
                cfg.settings = serde_json::json!({ "filter": { "chat": "hidden:demo" } });
            }
        }
        flow.private_targets = vec!["hidden:demo".into()];
        flow.sync_private_targets();
        let id = flow.id.clone();
        self.selected_flow = Some(id.clone());
        self.loaded_flow = None;
        self.selected_node = None;
        self.reset_canvas_selection();
        self.inspector_open = false;
        self.highlighted_run = None;
        self.dirty = false;
        self.autonomy_revoked_notice = false;
        self.measured_heights.borrow_mut().clear();
        self.needs_fit = true;
        model.update(cx, |m, cx| m.save_flow(flow, cx));
        cx.notify();
        Some(id)
    }

    /// Scenario helper: creates a blank workflow on the canvas.
    pub fn scenario_create_blank(&mut self, cx: &mut Context<Self>) -> Option<FlowId> {
        self.create_blank(cx);
        self.selected_flow.clone()
    }

    /// Scenario helper: opens the block picker modal (optionally in mid-wire insertion mode).
    pub fn scenario_open_picker(
        &mut self,
        edge_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_block_picker(edge_id.map(EdgeId::new), window, cx);
    }

    /// Scenario helper: closes the block picker modal.
    pub fn scenario_close_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_block_picker(window, cx);
    }

    /// Scenario helper: spawns a block by catalog ID (or inserts into the active picker edge).
    pub fn scenario_add_block(&mut self, catalog_id: &str, cx: &mut Context<Self>) {
        let edge = self.picker_insert_edge.take();
        self.picker_open = false;
        self.spawn_catalog_item(catalog_id, None, edge, cx);
    }

    /// Scenario helper: simulates hovering a wire to display its `+` / `×` controls.
    pub fn scenario_hover_edge(&mut self, edge_id: Option<String>, cx: &mut Context<Self>) {
        self.hovered_edge = edge_id.map(EdgeId::new);
        cx.notify();
    }

    /// Scenario helper: connects two ports directly.
    pub fn scenario_connect(&mut self, from: &str, port: &str, to: &str, cx: &mut Context<Self>) {
        self.connect_ports(NodeId::from(from), port.to_string(), NodeId::from(to), cx);
    }

    /// Scenario helper: removes an edge by ID.
    pub fn scenario_disconnect(&mut self, edge_id: &str, cx: &mut Context<Self>) {
        self.remove_edge(EdgeId::from(edge_id), cx);
    }

    /// Scenario helper: moves a node to explicit world coordinates.
    pub fn scenario_move_node(&mut self, node_id: &str, x: f32, y: f32, cx: &mut Context<Self>) {
        self.commit_node_move(NodeId::from(node_id), Pt::new(x, y), cx);
    }

    /// Scenario helper: deletes a node by ID.
    pub fn scenario_delete_node(&mut self, node_id: &str, cx: &mut Context<Self>) {
        self.delete_node_by_id(NodeId::from(node_id), cx);
    }

    /// Scenario helper: runs auto-layout ("Align").
    pub fn scenario_auto_layout(&mut self, cx: &mut Context<Self>) {
        self.auto_layout_current(cx);
    }

    /// Scenario helper: undoes the last edit.
    pub fn scenario_undo(&mut self, cx: &mut Context<Self>) {
        self.undo(cx);
    }

    /// Scenario helper: redoes the last undone edit.
    pub fn scenario_redo(&mut self, cx: &mut Context<Self>) {
        self.redo(cx);
    }

    /// Scenario helper: selects a node on the canvas and opens the right inspector on `tab`.
    pub fn scenario_select_node(&mut self, node_id: &str, tab: &str, cx: &mut Context<Self>) {
        self.inspector_tab = if tab == "data" {
            InspectorTab::Data
        } else {
            InspectorTab::Settings
        };
        if node_id == "none" {
            self.close_inspector_commit(cx);
        } else if node_id == "flow" {
            self.open_flow_settings(cx);
        } else {
            self.select_node(NodeId::from(node_id), true, cx);
        }
    }

    /// Scenario helper: opens/collapses the left menu or switches between `flows` and `blocks`.
    pub fn scenario_set_left(&mut self, open: bool, tab: Option<&str>, cx: &mut Context<Self>) {
        self.left_menu_open = open;
        if let Some(t) = tab {
            self.left_tab = if t == "blocks" {
                LeftTab::Blocks
            } else {
                LeftTab::Flows
            };
        }
        cx.notify();
    }

    /// Scenario helper: opens or collapses the bottom Pulse sheet.
    pub fn scenario_set_pulse(&mut self, open: bool, cx: &mut Context<Self>) {
        self.pulse_open = open;
        cx.notify();
    }

    /// Scenario helper: highlights the most recent run of the active flow on the canvas.
    pub fn scenario_highlight_latest_run(&mut self, cx: &mut Context<Self>) {
        if let Some(model) = self.model(cx)
            && let Some(entry) = model.read(cx).recent_runs().last().cloned()
        {
            self.highlight_run(entry.flow_id, entry.run_id, cx);
        }
    }

    /// Scenario helper: triggers a Dry Run on the currently selected flow.
    pub fn scenario_dry_run(&mut self, cx: &mut Context<Self>) {
        self.trigger_dry_run(cx);
    }

    /// Scenario helper: fits the active flow cleanly into the canvas viewport.
    pub fn scenario_fit(&mut self, cx: &mut Context<Self>) {
        self.fit_view(cx);
    }

    /// Scenario helper: zooms to an explicit factor around viewport center.
    pub fn scenario_zoom(&mut self, zoom: f32, cx: &mut Context<Self>) {
        let vp = self.viewport_bounds.get();
        let center = Pt::new(
            f32::from(vp.size.width) * 0.5,
            f32::from(vp.size.height) * 0.5,
        );
        self.camera.zoom_around(center, zoom);
        cx.notify();
    }

    pub fn scenario_open_ai_builder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_ai_builder(window, cx);
    }

    pub fn scenario_run_ai_builder(
        &mut self,
        prompt: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(builder) = self.visible_builder() {
            // A chat is open: the message goes into it.
            let session = builder.session.clone();
            session.update(cx, |s, cx| {
                s.send(
                    flux_agent::UserInput {
                        text: prompt.to_string(),
                        images: Vec::new(),
                        priority: None,
                    },
                    cx,
                )
            });
            return;
        }
        self.ai_builder_input
            .update(cx, |inp, cx| inp.set_text(prompt, cx));
        self.submit_ai_builder(window, cx);
    }

    pub fn scenario_close_ai_builder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_ai_builder(window, cx);
    }

    pub fn scenario_open_flow_settings(&mut self, cx: &mut Context<Self>) {
        self.open_flow_settings(cx);
    }

    pub fn scenario_create_project_group(&mut self, name: &str, cx: &mut Context<Self>) {
        self.create_project_group(name, cx);
    }
}
