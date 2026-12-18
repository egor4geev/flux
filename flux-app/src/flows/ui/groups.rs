//! Canvas groups and multi-selection: the coloured frames behind blocks (`Flow.zones`) that
//! templates draw, made by the user too.
//!
//! - Selection: ⇧/⌘-click toggles a block, ⇧-drag on the empty canvas draws a marquee, ⌘A takes
//!   every block, Esc lets go. Several blocks drag together and delete as one undo step; the
//!   right panel then shows a small card with their count and actions.
//! - A group: ⌘G (the dock button, the block menu, the card) fits a frame around the selected
//!   blocks and starts renaming it. Its title strip selects and drags it with the blocks inside
//!   (membership as auto-layout sees it: a block's centre in the frame), double-click renames,
//!   the right button opens its menu (rename, colour, select its blocks, ungroup); the corner
//!   handle resizes it. ⇧⌘G or ⌫ on a selected group removes the frame, the blocks stay.

use flux_flow::{Flow, NodeId, ZoneTone};
use gpui::{
    AnyElement, AppContext as _, Context, CursorStyle, Div, Focusable, FontWeight, MouseButton,
    MouseDownEvent, Pixels, Point, SharedString, Stateful, Window, actions, div, prelude::*, px,
};

use super::canvas::{PaintedZone, zone_tone_color};
use super::editor::{CanvasInteraction, FlowsView, NodeDrag};
use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{agent_registry, context_menu::ContextMenu};
use crate::flows::view::geometry::{Pt, Rect, delete_node};
use crate::flows::view::zones::{
    ZONE_TITLE_H, add_zone_around, clamp_zone_size, move_zone_with_members, next_zone_title,
    next_zone_tone, node_world_rects, unique_zone_id, zone_member_ids, zone_rect,
};
use crate::i18n::{tr, trn};

actions!(
    flows,
    [
        /// ⌘A (Windows: Ctrl+A): selects every block of the canvas.
        SelectAllNodes,
        /// ⌘G (Windows: Ctrl+G): puts the selected blocks into a new group.
        GroupSelection,
        /// ⇧⌘G (Windows: Ctrl+Shift+G): removes the selected group, or the groups of the
        /// selected blocks; the blocks stay.
        Ungroup,
        /// The group menu: renames the selected group in place.
        RenameZone,
        /// Enter while a group's title is edited.
        ConfirmZoneRename,
        /// Esc while a group's title is edited.
        CancelZoneRename,
        /// The group menu: selects the blocks inside the selected group.
        SelectZoneBlocks,
        /// The group menu: colours.
        ZoneToneInput,
        ZoneToneAutonomous,
        ZoneToneApproval,
        ZoneToneNeutral,
        /// The empty canvas menu: a new empty group where the menu was opened.
        NewZoneHere,
    ]
);

/// Default size of a group made on the empty canvas (world px).
const NEW_ZONE_W: f32 = 360.0;
const NEW_ZONE_H: f32 = 220.0;
/// The pointer travel that makes a press a drag (window px).
const DRAG_THRESHOLD: f32 = 3.0;

/// A group dragged by its title strip, with the blocks that were inside it when it started.
#[derive(Debug, Clone)]
pub(crate) struct ZoneDrag {
    pub zone_id: String,
    pub start_window: Point<Pixels>,
    pub delta: Pt,
    pub members: Vec<NodeId>,
    pub moved: bool,
}

/// A group resized by its corner handle (world sizes).
#[derive(Debug, Clone)]
pub(crate) struct ZoneResize {
    pub zone_id: String,
    pub start_window: Point<Pixels>,
    pub orig_size: (f32, f32),
    pub size: (f32, f32),
    pub moved: bool,
}

/// A ⇧-drag marquee on the empty canvas (canvas-local screen points): `base` is the selection it
/// adds to, `hits` the blocks it touches now.
#[derive(Debug, Clone)]
pub(crate) struct Marquee {
    pub start: Pt,
    pub current: Pt,
    pub base: Vec<NodeId>,
    pub hits: Vec<NodeId>,
}

impl Marquee {
    pub(super) fn rect(&self) -> Rect {
        Rect {
            min_x: self.start.x.min(self.current.x),
            min_y: self.start.y.min(self.current.y),
            max_x: self.start.x.max(self.current.x),
            max_y: self.start.y.max(self.current.y),
        }
    }
}

impl FlowsView {
    // --- Selection ---

    /// The selected blocks: several, one (the inspected block), or none.
    pub(super) fn selected_node_ids(&self) -> Vec<NodeId> {
        if self.multi_selection.len() >= 2 {
            self.multi_selection.clone()
        } else {
            self.selected_node.iter().cloned().collect()
        }
    }

    /// Whether a block is drawn selected (a running marquee previews what it will add).
    pub(super) fn is_node_selected(&self, id: &NodeId) -> bool {
        if let Some(CanvasInteraction::Marquee(m)) = &self.interaction {
            return m.base.contains(id) || m.hits.contains(id);
        }
        if self.multi_selection.len() >= 2 {
            self.multi_selection.contains(id)
        } else {
            self.selected_node.as_ref() == Some(id)
        }
    }

    /// Replaces the selection: none closes the panel, one opens its settings, several show the
    /// selection card.
    pub(super) fn set_node_selection(&mut self, ids: Vec<NodeId>, cx: &mut Context<Self>) {
        let flow = self.current_flow(cx);
        let mut unique: Vec<NodeId> = Vec::with_capacity(ids.len());
        for id in ids {
            let exists = flow.as_ref().is_some_and(|f| f.node(&id).is_some());
            if exists && !unique.contains(&id) {
                unique.push(id);
            }
        }
        self.selected_zone = None;
        match unique.len() {
            0 => {
                if self.selected_node.is_some() || self.multi_selection.len() >= 2 {
                    self.close_inspector_commit(cx);
                }
                self.multi_selection.clear();
            }
            1 => {
                self.multi_selection.clear();
                let id = unique.remove(0);
                self.select_node(id, true, cx);
            }
            _ => {
                if self.dirty {
                    self.save_current(false, cx);
                }
                self.selected_node = None;
                self.leaving_inspector_node = None;
                self.multi_selection = unique;
                self.inspector_open = true;
            }
        }
        cx.notify();
    }

    fn toggle_node_selection(&mut self, id: NodeId, cx: &mut Context<Self>) {
        let mut ids = self.selected_node_ids();
        if let Some(pos) = ids.iter().position(|n| n == &id) {
            ids.remove(pos);
        } else {
            ids.push(id);
        }
        self.set_node_selection(ids, cx);
    }

    /// Another workflow on the canvas: nothing of the old one stays selected.
    pub(super) fn reset_canvas_selection(&mut self) {
        self.multi_selection.clear();
        self.selected_zone = None;
        self.renaming_zone = None;
        self.zone_rename_focus_out = None;
    }

    /// Drops selected blocks and groups the flow no longer has (after an edit, undo or redo).
    pub(super) fn prune_canvas_selection(&mut self, flow: &Flow, cx: &mut Context<Self>) {
        if self
            .selected_zone
            .as_ref()
            .is_some_and(|id| !flow.zones.iter().any(|z| &z.id == id))
        {
            self.selected_zone = None;
        }
        if self
            .renaming_zone
            .as_ref()
            .is_some_and(|id| !flow.zones.iter().any(|z| &z.id == id))
        {
            self.renaming_zone = None;
        }
        if self.multi_selection.len() < 2 {
            self.multi_selection.clear();
            return;
        }
        self.multi_selection.retain(|id| flow.node(id).is_some());
        match self.multi_selection.len() {
            0 => {
                self.inspector_open = false;
            }
            1 => {
                let id = self.multi_selection.remove(0);
                self.select_node(id, true, cx);
            }
            _ => {}
        }
    }

    /// The left button on a block card: ⇧/⌘ toggles it in the selection; otherwise a drag starts
    /// (of every selected block, when it is one of several).
    pub(super) fn on_node_mouse_down(
        &mut self,
        node_id: NodeId,
        world_pos: Pt,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.commit_zone_rename(cx);
        if event.modifiers.shift || event.modifiers.secondary() {
            self.toggle_node_selection(node_id, cx);
            return;
        }
        let companions = if self.multi_selection.len() >= 2 && self.is_node_selected(&node_id) {
            let flow = self.current_flow(cx);
            self.multi_selection
                .iter()
                .filter(|id| **id != node_id)
                .filter_map(|id| {
                    let node = flow.as_ref()?.node(id)?;
                    Some((id.clone(), Pt::new(node.position.x, node.position.y)))
                })
                .collect()
        } else {
            Vec::new()
        };
        self.interaction = Some(CanvasInteraction::NodeDrag(NodeDrag {
            node_id,
            start_window: event.position,
            orig_pos: world_pos,
            current_pos: world_pos,
            moved: false,
            companions,
        }));
        cx.notify();
    }

    /// Moves several blocks at once (one undo step).
    pub(super) fn commit_nodes_move(&mut self, moves: Vec<(NodeId, Pt)>, cx: &mut Context<Self>) {
        self.mutate_current_flow(cx, |flow| {
            let mut changed = false;
            for (id, pos) in &moves {
                if let Some(node) = flow.nodes.iter_mut().find(|n| &n.id == id) {
                    let (x, y) = (pos.x.round(), pos.y.round());
                    if (node.position.x - x).abs() >= 0.5 || (node.position.y - y).abs() >= 0.5 {
                        node.position.x = x;
                        node.position.y = y;
                        changed = true;
                    }
                }
            }
            changed
        });
    }

    /// Deletes every selected block (one undo step).
    pub(super) fn delete_selected_nodes(&mut self, cx: &mut Context<Self>) {
        let ids = self.selected_node_ids();
        if ids.is_empty() {
            return;
        }
        let deleted = self.mutate_current_flow(cx, |flow| {
            let mut any = false;
            for id in &ids {
                any |= delete_node(flow, id);
            }
            any
        });
        if deleted {
            {
                let mut heights = self.measured_heights.borrow_mut();
                for id in &ids {
                    heights.remove(id);
                }
            }
            self.multi_selection.clear();
            self.selected_node = None;
            self.inspector_open = false;
            cx.notify();
        }
    }

    pub(super) fn select_all_nodes(&mut self, cx: &mut Context<Self>) {
        if let Some(flow) = self.current_flow(cx) {
            self.set_node_selection(flow.nodes.iter().map(|n| n.id.clone()).collect(), cx);
        }
    }

    /// Esc on the canvas: lets go of a selected group or several selected blocks.
    pub(super) fn clear_canvas_selection(&mut self, cx: &mut Context<Self>) -> bool {
        if self.selected_zone.take().is_some() {
            cx.notify();
            return true;
        }
        if self.multi_selection.len() >= 2 {
            self.close_inspector_commit(cx);
            return true;
        }
        false
    }

    // --- Groups ---

    /// World rects of the blocks as drawn in the last frame, else from their stored positions.
    fn current_node_rects(&self, flow: &Flow, cx: &Context<Self>) -> Vec<(NodeId, Rect)> {
        let drawn = self.node_world_rects.borrow();
        if flow
            .nodes
            .iter()
            .all(|n| drawn.iter().any(|(id, _)| id == &n.id))
        {
            return drawn.clone();
        }
        drop(drawn);
        let agents = agent_registry::enabled_factories(cx).len().max(1);
        node_world_rects(flow, &self.measured_heights.borrow(), agents)
    }

    /// ⌘G: a new group around the selected blocks, selected and with its title in edit.
    pub(super) fn group_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids = self.selected_node_ids();
        let Some(flow) = self.current_flow(cx) else {
            return;
        };
        let rects: Vec<Rect> = self
            .current_node_rects(&flow, cx)
            .into_iter()
            .filter(|(id, _)| ids.contains(id))
            .map(|(_, r)| r)
            .collect();
        if rects.is_empty() {
            return;
        }
        let title = next_zone_title(&flow, tr("Block group"));
        let mut created = None;
        self.mutate_current_flow(cx, |flow| {
            created = add_zone_around(flow, &rects, &title);
            created.is_some()
        });
        if let Some(zone_id) = created {
            self.set_node_selection(Vec::new(), cx);
            self.selected_zone = Some(zone_id.clone());
            self.start_zone_rename(zone_id, window, cx);
        }
    }

    /// ⇧⌘G: removes the selected group, or every group holding a selected block.
    pub(super) fn ungroup(&mut self, cx: &mut Context<Self>) {
        let Some(flow) = self.current_flow(cx) else {
            return;
        };
        let doomed: Vec<String> = if let Some(id) = self.selected_zone.clone() {
            vec![id]
        } else {
            let ids = self.selected_node_ids();
            let rects = self.current_node_rects(&flow, cx);
            flow.zones
                .iter()
                .filter(|z| {
                    zone_member_ids(zone_rect(z), &rects)
                        .iter()
                        .any(|m| ids.contains(m))
                })
                .map(|z| z.id.clone())
                .collect()
        };
        if doomed.is_empty() {
            return;
        }
        let removed = self.mutate_current_flow(cx, |flow| {
            let before = flow.zones.len();
            flow.zones.retain(|z| !doomed.contains(&z.id));
            flow.zones.len() != before
        });
        if removed {
            self.selected_zone = None;
            self.renaming_zone = None;
            cx.notify();
        }
    }

    fn select_zone(&mut self, zone_id: String, cx: &mut Context<Self>) {
        if self.selected_node.is_some() || self.multi_selection.len() >= 2 {
            self.close_inspector_commit(cx);
        }
        self.selected_zone = Some(zone_id);
        cx.notify();
    }

    fn set_zone_tone(&mut self, tone: ZoneTone, cx: &mut Context<Self>) {
        let Some(zone_id) = self.selected_zone.clone() else {
            return;
        };
        self.mutate_current_flow(cx, |flow| {
            match flow.zones.iter_mut().find(|z| z.id == zone_id) {
                Some(zone) if zone.tone != tone => {
                    zone.tone = tone;
                    true
                }
                _ => false,
            }
        });
    }

    fn select_zone_blocks(&mut self, cx: &mut Context<Self>) {
        let Some(flow) = self.current_flow(cx) else {
            return;
        };
        let Some(zone) = self
            .selected_zone
            .as_ref()
            .and_then(|id| flow.zones.iter().find(|z| &z.id == id))
        else {
            return;
        };
        let members = zone_member_ids(zone_rect(zone), &self.current_node_rects(&flow, cx));
        self.set_node_selection(members, cx);
    }

    fn add_empty_zone_at(&mut self, at: Pt, window: &mut Window, cx: &mut Context<Self>) {
        let Some(flow) = self.current_flow(cx) else {
            return;
        };
        let title = next_zone_title(&flow, tr("Block group"));
        let mut created = None;
        self.mutate_current_flow(cx, |flow| {
            let id = unique_zone_id(flow);
            let tone = next_zone_tone(flow);
            flow.zones.push(flux_flow::Zone {
                id: id.clone(),
                title: title.clone(),
                tone,
                x: at.x.round(),
                y: at.y.round(),
                width: NEW_ZONE_W,
                height: NEW_ZONE_H,
            });
            created = Some(id);
            true
        });
        if let Some(zone_id) = created {
            self.set_node_selection(Vec::new(), cx);
            self.selected_zone = Some(zone_id.clone());
            self.start_zone_rename(zone_id, window, cx);
        }
    }

    // --- Title strip, corner handle, rename ---

    /// The left button on a group's title strip: double-click renames, otherwise the group is
    /// selected and a drag of it (with the blocks inside) starts.
    pub(super) fn on_zone_title_mouse_down(
        &mut self,
        zone_id: String,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.renaming_zone.as_ref() == Some(&zone_id) {
            return;
        }
        window.focus(&self.focus_handle);
        self.commit_zone_rename(cx);
        self.select_zone(zone_id.clone(), cx);
        if event.click_count >= 2 {
            self.start_zone_rename(zone_id, window, cx);
            return;
        }
        let Some(flow) = self.current_flow(cx) else {
            return;
        };
        let Some(zone) = flow.zones.iter().find(|z| z.id == zone_id) else {
            return;
        };
        let members = zone_member_ids(zone_rect(zone), &self.current_node_rects(&flow, cx));
        self.interaction = Some(CanvasInteraction::ZoneDrag(ZoneDrag {
            zone_id,
            start_window: event.position,
            delta: Pt::default(),
            members,
            moved: false,
        }));
        cx.notify();
    }

    /// The left button on a group's corner handle: a resize starts from the drawn size.
    pub(super) fn on_zone_resize_mouse_down(
        &mut self,
        zone_id: String,
        drawn_size: (f32, f32),
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.commit_zone_rename(cx);
        self.select_zone(zone_id.clone(), cx);
        self.interaction = Some(CanvasInteraction::ZoneResize(ZoneResize {
            zone_id,
            start_window: event.position,
            orig_size: drawn_size,
            size: drawn_size,
            moved: false,
        }));
        cx.notify();
    }

    /// Mouse move during a group drag or resize; `true` when it was one of them.
    pub(super) fn update_zone_gesture(&mut self, position: Point<Pixels>) -> bool {
        let zoom = self.camera.zoom.max(0.01);
        match &mut self.interaction {
            Some(CanvasInteraction::ZoneDrag(drag)) => {
                let dx = f32::from(position.x - drag.start_window.x);
                let dy = f32::from(position.y - drag.start_window.y);
                if dx.abs() > DRAG_THRESHOLD || dy.abs() > DRAG_THRESHOLD {
                    drag.moved = true;
                }
                if drag.moved {
                    drag.delta = Pt::new((dx / zoom).round(), (dy / zoom).round());
                }
                true
            }
            Some(CanvasInteraction::ZoneResize(resize)) => {
                let dx = f32::from(position.x - resize.start_window.x);
                let dy = f32::from(position.y - resize.start_window.y);
                if dx.abs() > DRAG_THRESHOLD || dy.abs() > DRAG_THRESHOLD {
                    resize.moved = true;
                }
                if resize.moved {
                    resize.size = clamp_zone_size(
                        resize.orig_size.0 + dx / zoom,
                        resize.orig_size.1 + dy / zoom,
                    );
                }
                true
            }
            _ => false,
        }
    }

    pub(super) fn finish_zone_drag(&mut self, drag: ZoneDrag, cx: &mut Context<Self>) {
        if drag.moved {
            self.mutate_current_flow(cx, |flow| {
                move_zone_with_members(
                    flow,
                    &drag.zone_id,
                    &drag.members,
                    drag.delta.x,
                    drag.delta.y,
                )
            });
        }
        cx.notify();
    }

    pub(super) fn finish_zone_resize(&mut self, resize: ZoneResize, cx: &mut Context<Self>) {
        if resize.moved {
            let (w, h) = resize.size;
            self.mutate_current_flow(cx, |flow| {
                match flow.zones.iter_mut().find(|z| z.id == resize.zone_id) {
                    Some(zone) if zone.width != w || zone.height != h => {
                        zone.width = w;
                        zone.height = h;
                        true
                    }
                    _ => false,
                }
            });
        }
        cx.notify();
    }

    /// A ⇧-drag on the empty canvas starts a marquee that adds to the selection.
    pub(super) fn start_marquee(&mut self, local: Pt, cx: &mut Context<Self>) {
        self.selected_zone = None;
        self.interaction = Some(CanvasInteraction::Marquee(Marquee {
            start: local,
            current: local,
            base: self.selected_node_ids(),
            hits: Vec::new(),
        }));
        cx.notify();
    }

    pub(super) fn update_marquee(&mut self, local: Pt) -> bool {
        let camera = self.camera;
        let rects = self.node_world_rects.borrow();
        let Some(CanvasInteraction::Marquee(marquee)) = &mut self.interaction else {
            return false;
        };
        marquee.current = local;
        let screen = marquee.rect();
        let world = Rect {
            min_x: camera
                .screen_to_world(Pt::new(screen.min_x, screen.min_y))
                .x,
            min_y: camera
                .screen_to_world(Pt::new(screen.min_x, screen.min_y))
                .y,
            max_x: camera
                .screen_to_world(Pt::new(screen.max_x, screen.max_y))
                .x,
            max_y: camera
                .screen_to_world(Pt::new(screen.max_x, screen.max_y))
                .y,
        };
        marquee.hits = rects
            .iter()
            .filter(|(_, r)| r.intersects(world))
            .map(|(id, _)| id.clone())
            .collect();
        true
    }

    pub(super) fn finish_marquee(&mut self, marquee: Marquee, cx: &mut Context<Self>) {
        let r = marquee.rect();
        if r.width() > DRAG_THRESHOLD || r.height() > DRAG_THRESHOLD {
            let mut ids = marquee.base;
            ids.extend(marquee.hits);
            self.set_node_selection(ids, cx);
        }
        cx.notify();
    }

    pub(super) fn start_zone_rename(
        &mut self,
        zone_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(title) = self.current_flow(cx).and_then(|f| {
            f.zones
                .iter()
                .find(|z| z.id == zone_id)
                .map(|z| z.title.clone())
        }) else {
            return;
        };
        self.renaming_zone = Some(zone_id);
        self.zone_title_input.update(cx, |input, cx| {
            input.set_text(&title, cx);
            input.select_all(cx);
        });
        let focus = self.zone_title_input.focus_handle(cx);
        window.focus(&focus);
        self.zone_rename_focus_out = Some(cx.on_focus_out(&focus, window, |this, _, _, cx| {
            this.commit_zone_rename(cx);
        }));
        cx.notify();
    }

    /// Saves the edited title (an empty one keeps the old title).
    pub(super) fn commit_zone_rename(&mut self, cx: &mut Context<Self>) {
        let Some(zone_id) = self.renaming_zone.take() else {
            return;
        };
        self.zone_rename_focus_out = None;
        let title = self.zone_title_input.read(cx).text().trim().to_string();
        if !title.is_empty() {
            self.mutate_current_flow(cx, |flow| {
                match flow.zones.iter_mut().find(|z| z.id == zone_id) {
                    Some(zone) if zone.title != title => {
                        zone.title = title.clone();
                        true
                    }
                    _ => false,
                }
            });
        }
        cx.notify();
    }

    fn cancel_zone_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.zone_rename_focus_out = None;
        if self.renaming_zone.take().is_some() {
            window.focus(&self.focus_handle);
            cx.notify();
        }
    }

    // --- Menus ---

    /// The right button on a block: it joins the selection (or becomes it) and its menu opens.
    pub(super) fn open_node_menu(
        &mut self,
        node_id: NodeId,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_node_selected(&node_id) {
            self.set_node_selection(vec![node_id], cx);
        }
        let single = self.selected_node_ids().len() == 1;
        window.focus(&self.focus_handle);
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry(tr("Group"), GroupSelection)
                .entry_if(single, tr("Duplicate"), super::editor::DuplicateSelected)
                .separator()
                .entry(tr("Delete"), super::editor::DeleteSelected)
        });
        self.show_canvas_menu(menu, position, window, cx);
    }

    /// The right button on a group's title strip: the group is selected and its menu opens.
    pub(super) fn open_zone_menu(
        &mut self,
        zone_id: String,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.commit_zone_rename(cx);
        self.select_zone(zone_id, cx);
        window.focus(&self.focus_handle);
        let ui = Theme::ui(cx);
        let tones = [
            (tr("Cyan"), ZoneTone::Input),
            (tr("Green"), ZoneTone::Autonomous),
            (tr("Yellow"), ZoneTone::Approval),
            (tr("Gray"), ZoneTone::Neutral),
        ];
        let menu = cx.new(|cx| {
            let mut menu = ContextMenu::new(window, cx)
                .entry(tr("Rename"), RenameZone)
                .separator();
            for (label, tone) in tones {
                let color = zone_tone_color(tone, ui);
                menu = match tone {
                    ZoneTone::Input => {
                        menu.entry_with_icon(label, IconName::Dot, color, ZoneToneInput)
                    }
                    ZoneTone::Autonomous => {
                        menu.entry_with_icon(label, IconName::Dot, color, ZoneToneAutonomous)
                    }
                    ZoneTone::Approval => {
                        menu.entry_with_icon(label, IconName::Dot, color, ZoneToneApproval)
                    }
                    ZoneTone::Neutral => {
                        menu.entry_with_icon(label, IconName::Dot, color, ZoneToneNeutral)
                    }
                };
            }
            menu.separator()
                .entry(tr("Select group blocks"), SelectZoneBlocks)
                .entry(tr("Ungroup"), Ungroup)
        });
        self.show_canvas_menu(menu, position, window, cx);
    }

    /// The right button on the canvas: a block's menu over a block, else «New group» here.
    pub(super) fn on_canvas_right_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.current_flow(cx).is_none() {
            return;
        }
        self.commit_zone_rename(cx);
        let vp = self.viewport_bounds.get();
        let local = Pt::new(
            f32::from(event.position.x - vp.origin.x),
            f32::from(event.position.y - vp.origin.y),
        );
        if self.point_over_overlay(local, cx) {
            return;
        }
        let world = self.camera.screen_to_world(local);
        let hit = self
            .node_world_rects
            .borrow()
            .iter()
            .rev()
            .find(|(_, r)| r.contains(world))
            .map(|(id, _)| id.clone());
        if let Some(node_id) = hit {
            self.open_node_menu(node_id, event.position, window, cx);
            return;
        }
        self.new_zone_point = Some(Pt::new(world.x - 24.0, world.y - 24.0));
        window.focus(&self.focus_handle);
        let menu = cx.new(|cx| ContextMenu::new(window, cx).entry(tr("New group"), NewZoneHere));
        self.show_canvas_menu(menu, event.position, window, cx);
    }

    /// The group actions on the view's root.
    pub(super) fn group_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &SelectAllNodes, window, cx| {
            if !this.is_any_text_input_focused(window, cx) {
                this.select_all_nodes(cx);
            }
        }))
        .on_action(cx.listener(|this, _: &GroupSelection, window, cx| {
            if !this.is_any_text_input_focused(window, cx) {
                this.group_selection(window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &Ungroup, window, cx| {
            if !this.is_any_text_input_focused(window, cx) {
                this.ungroup(cx);
            }
        }))
        .on_action(cx.listener(|this, _: &RenameZone, window, cx| {
            if let Some(id) = this.selected_zone.clone() {
                this.start_zone_rename(id, window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &ConfirmZoneRename, window, cx| {
            this.commit_zone_rename(cx);
            window.focus(&this.focus_handle);
        }))
        .on_action(cx.listener(|this, _: &CancelZoneRename, window, cx| {
            this.cancel_zone_rename(window, cx);
        }))
        .on_action(cx.listener(|this, _: &SelectZoneBlocks, _, cx| {
            this.select_zone_blocks(cx);
        }))
        .on_action(cx.listener(|this, _: &ZoneToneInput, _, cx| {
            this.set_zone_tone(ZoneTone::Input, cx);
        }))
        .on_action(cx.listener(|this, _: &ZoneToneAutonomous, _, cx| {
            this.set_zone_tone(ZoneTone::Autonomous, cx);
        }))
        .on_action(cx.listener(|this, _: &ZoneToneApproval, _, cx| {
            this.set_zone_tone(ZoneTone::Approval, cx);
        }))
        .on_action(cx.listener(|this, _: &ZoneToneNeutral, _, cx| {
            this.set_zone_tone(ZoneTone::Neutral, cx);
        }))
        .on_action(cx.listener(|this, _: &NewZoneHere, window, cx| {
            if let Some(at) = this.new_zone_point.take() {
                this.add_empty_zone_at(at, window, cx);
            }
        }))
    }

    /// Scenario helper: selects the blocks `ids` (several show the selection card).
    #[cfg(feature = "scenario")]
    pub fn scenario_select_nodes(&mut self, ids: &[&str], cx: &mut Context<Self>) {
        let ids = ids.iter().map(|id| NodeId::from(*id)).collect();
        self.set_node_selection(ids, cx);
    }

    /// Scenario helper: selects the group `zone_id`.
    #[cfg(feature = "scenario")]
    pub fn scenario_select_zone(&mut self, zone_id: &str, cx: &mut Context<Self>) {
        self.select_zone(zone_id.to_string(), cx);
    }

    // --- Canvas overlay ---

    /// A group's interactive parts over the painted frame: the title strip (select, drag,
    /// double-click rename, menu) with the inline title editor, and the corner resize handle.
    pub(super) fn render_zone_overlay(
        &self,
        zone: PaintedZone,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let z = self.camera.zoom;
        let (font_px, dot_px, strip_h) = zone_title_metrics(z);
        let handle_px = (14.0 * z).clamp(10.0, 18.0);
        let renaming = self.renaming_zone.as_ref() == Some(&zone.id);
        let dragging = matches!(
            &self.interaction,
            Some(CanvasInteraction::ZoneDrag(d)) if d.zone_id == zone.id && d.moved
        );
        let title: AnyElement = if renaming {
            div()
                .key_context("FlowsZoneRename")
                .w(px(220.))
                .child(self.zone_title_input.clone())
                .into_any_element()
        } else {
            div()
                .min_w_0()
                .truncate()
                .text_size(px(font_px))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if zone.selected { ui.foreground } else { ui.dim })
                .child(zone.title.to_uppercase())
                .into_any_element()
        };
        let down_id = zone.id.clone();
        let menu_id = zone.id.clone();
        let strip = div()
            .id(SharedString::from(format!("zone-title-{}", zone.id)))
            .absolute()
            .left(px(zone.title_left))
            .top(px(zone.rect.min_y))
            .w(px(zone.rect.max_x - zone.title_left))
            .h(px(strip_h))
            .pl(px(14.0 * z))
            .pr(px(10.0 * z))
            .flex()
            .items_center()
            .gap(px((6.0 * z).max(3.0)))
            .when(dragging, |el| el.cursor_grabbing())
            .when(!dragging && !renaming, |el| el.cursor_grab())
            .child(
                div()
                    .flex_none()
                    .size(px(dot_px))
                    .rounded_full()
                    .bg(zone.color),
            )
            .child(title)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.on_zone_title_mouse_down(down_id.clone(), event, window, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_zone_menu(menu_id.clone(), event.position, window, cx);
                }),
            );
        let resize_id = zone.id.clone();
        let drawn_size = (zone.world.width(), zone.world.height());
        let handle = div()
            .id(SharedString::from(format!("zone-resize-{}", zone.id)))
            .absolute()
            .left(px(zone.rect.max_x - handle_px - 3.0))
            .top(px(zone.rect.max_y - handle_px - 3.0))
            .size(px(handle_px))
            .rounded_br(px(handle_px * 0.6))
            .border_r_2()
            .border_b_2()
            .border_color(if zone.selected { ui.accent } else { zone.color })
            .cursor(CursorStyle::ResizeUpLeftDownRight)
            .opacity(if zone.selected { 1.0 } else { 0.0 })
            .hover(|s| s.opacity(1.0))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.on_zone_resize_mouse_down(
                        resize_id.clone(),
                        drawn_size,
                        event,
                        window,
                        cx,
                    );
                }),
            );
        vec![strip.into_any_element(), handle.into_any_element()]
    }

    // --- Panels ---

    /// The right panel with several blocks selected: their count and what can be done with them.
    pub(super) fn render_multi_select_body(
        &self,
        body: Stateful<Div>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let count = self.multi_selection.len();
        body.child(
            div()
                .p_3()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ui.foreground)
                        .child(trn(count, "{n} block selected", "{n} blocks selected")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .id("insp-group-selection")
                                .flex_1()
                                .h(px(28.))
                                .px_2p5()
                                .rounded(px(RADIUS_SM))
                                .border_1()
                                .border_color(ui.input_border)
                                .bg(ui.input_background)
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap_1p5()
                                .text_size(px(theme::TEXT_XS))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(ui.foreground)
                                .cursor_pointer()
                                .hover(move |s| s.bg(ui.hover))
                                .tooltip(ui::tooltip(
                                    tr("Group selected blocks"),
                                    ui::shortcut_for(&GroupSelection, cx),
                                ))
                                .child(icon(IconName::Board, ui.text_muted).size(px(12.)))
                                .child(tr("Group"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.group_selection(window, cx);
                                })),
                        )
                        .child(
                            div()
                                .id("insp-delete-selection")
                                .h(px(28.))
                                .px_2p5()
                                .rounded(px(RADIUS_SM))
                                .border_1()
                                .border_color(UiColors::tint(ui.error, 0.42))
                                .bg(UiColors::tint(ui.error, 0.12))
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap_1p5()
                                .text_size(px(theme::TEXT_XS))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(ui.error)
                                .cursor_pointer()
                                .hover(move |s| s.bg(UiColors::tint(ui.error, 0.22)))
                                .child(icon(IconName::Trash, ui.error).size(px(12.)))
                                .child(tr("Delete"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.delete_selected_nodes(cx);
                                })),
                        ),
                ),
        )
    }
}

/// The title strip's text size, colour dot and height at zoom `z`.
fn zone_title_metrics(z: f32) -> (f32, f32, f32) {
    (
        (10.0 * z).clamp(7.0, 14.0),
        (6.0 * z).clamp(4.0, 9.0),
        (ZONE_TITLE_H * z).max(16.0),
    )
}

/// The screen size a group's title takes in its strip (padding, dot, the uppercase title), so the
/// canvas can keep two groups' titles apart. The text width is estimated, not measured.
pub(super) fn zone_title_size(title: &str, z: f32) -> (f32, f32) {
    let (font_px, dot_px, strip_h) = zone_title_metrics(z);
    let text = title.chars().count() as f32 * font_px * 0.7;
    (
        14.0 * z + dot_px + (6.0 * z).max(3.0) + text + 10.0 * z,
        strip_h,
    )
}
