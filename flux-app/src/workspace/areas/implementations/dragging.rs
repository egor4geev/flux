//! Dragging tabs, and files of the tree, over the areas: along a strip, to another one, over the
//! content — into the area or to a new one at the edge.

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, Context, DragMoveEvent, EntityId, Pixels, Point, Window, div, px,
    relative,
};

use crate::agents::chat::DraggedAgentChat;
use crate::base::DraggedEntry;
use crate::base::components::RADIUS_MD;
use crate::base::motion::Appear;
use crate::base::theme::{Theme, UiColors};
use crate::editor::DraggedEditorTab;
use crate::git::window::DraggedLogTab;
use crate::terminal::api::DraggedTerminal;
use crate::workspace::areas::implementations::{columns, drop_target};
use crate::workspace::areas::{DraggedTab, DropZone, TabArea, TabDrop};
use crate::workspace::{TabItem, Workspace, insertion_index};

/// How far the highlight of a landing place keeps from the edges of the content.
const HIGHLIGHT_INSET: f32 = 6.;

impl Workspace {
    /// Follows what is dragged over a part of an area: the marker or the highlight shows where it
    /// would land.
    pub(in crate::workspace) fn follow_drags<E: InteractiveElement>(
        element: E,
        zone: DropZone,
        cx: &Context<Self>,
    ) -> E {
        let element = follow(element, zone, cx, |dragged: &DraggedEditorTab| {
            Some(Some(dragged.editor.entity_id()))
        });
        let element = follow(element, zone, cx, |dragged: &DraggedTerminal| {
            Some(Some(dragged.group.entity_id()))
        });
        let element = follow(element, zone, cx, |dragged: &DraggedLogTab| {
            Some(Some(dragged.view.entity_id()))
        });
        let element = follow(element, zone, cx, |dragged: &DraggedAgentChat| {
            Some(Some(dragged.chat.entity_id()))
        });
        let element = follow(element, zone, cx, |dragged: &DraggedTab| {
            Some(Some(dragged.id))
        });
        // A folder has no tab.
        follow(element, zone, cx, |dragged: &DraggedEntry| {
            (!dragged.is_dir).then_some(None)
        })
    }

    /// Takes what is dropped where the marker or the highlight shows.
    pub(in crate::workspace) fn accept_drops<E: InteractiveElement>(
        element: E,
        cx: &Context<Self>,
    ) -> E {
        element
            .on_drop(cx.listener(|this, dragged: &DraggedEditorTab, window, cx| {
                this.drop_tab(dragged.editor.entity_id(), window, cx)
            }))
            .on_drop(cx.listener(|this, dragged: &DraggedTerminal, window, cx| {
                this.drop_terminal(dragged.group.clone(), window, cx);
                this.areas.take_landing();
            }))
            .on_drop(cx.listener(|this, dragged: &DraggedLogTab, window, cx| {
                this.drop_log(dragged.view.clone(), window, cx);
                this.areas.take_landing();
            }))
            .on_drop(cx.listener(|this, dragged: &DraggedAgentChat, window, cx| {
                this.drop_claude(dragged.chat.clone(), window, cx);
                this.areas.take_landing();
            }))
            .on_drop(cx.listener(|this, dragged: &DraggedTab, window, cx| {
                this.drop_tab(dragged.id, window, cx)
            }))
            .on_drop(cx.listener(|this, dragged: &DraggedEntry, window, cx| {
                let area = this.tab_drop.map(|drop| drop.area);
                let to = this.take_tab_drop();
                let area = this.areas.take_landing().or(area).unwrap_or_default();
                if !dragged.is_dir {
                    this.open_in_area(dragged.path.clone(), area, Some(to), window, cx)
                }
            }))
    }

    fn drop_tab(&mut self, id: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.take_tab_drop();
        if let Some(from) = self.index_of_item(id) {
            self.move_tab(from, to, window, cx);
        }
        self.areas.take_landing();
    }

    /// Something is dragged at `position`; `bounds` are the zone's. `tab` — the tab it is, if any.
    fn drag_over(
        &mut self,
        zone: DropZone,
        tab: Option<EntityId>,
        position: Point<Pixels>,
        bounds: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let from = tab.and_then(|id| self.index_of_item(id));
        let drop = match zone {
            _ if !bounds.contains(&position) => None,
            DropZone::Strip(area) => Some(self.strip_drop(area, from, position.x)),
            DropZone::Content(area) => {
                let x = f32::from(position.x - bounds.left());
                self.content_drop(area, tab, x, f32::from(bounds.size.width), cx)
            }
        };
        let over_this = self.tab_drop.is_some_and(|drop| drop.zone == zone);
        // Outside, the mark of another part stays: that part follows the pointer itself.
        if self.tab_drop != drop && (drop.is_some() || over_this) {
            self.tab_drop = drop;
            cx.notify();
        }
    }

    fn strip_drop(&self, area: TabArea, from: Option<usize>, x: Pixels) -> TabDrop {
        let places = self.tab_places();
        let scroll = &self.tab_strip.of(area).scroll;
        let centers: Vec<Pixels> = (0..self.areas.strip(&places, area).len())
            .filter_map(|index| scroll.bounds_for_item(index))
            .map(|tab| tab.center().x)
            .collect();
        let place = self.drop_place(area, from, insertion_index(&centers, x));
        let zone = DropZone::Strip(area);
        let (area, within) = match self.areas.folded() {
            true => self.areas.folded_landing(&places, from, place),
            false => (area, place),
        };
        TabDrop {
            zone,
            area,
            place: Some(place),
            to: self.areas.landing_place(&places, area, Some(within)),
        }
    }

    /// Over the content a tab makes a new area at the edge, or joins this one. `None` — it is in it
    /// already, or the content takes it itself: a chat mentions a file dropped on it.
    fn content_drop(
        &self,
        over: TabArea,
        tab: Option<EntityId>,
        x: f32,
        width: f32,
        cx: &App,
    ) -> Option<TabDrop> {
        let open = self.open_areas();
        let gap = crate::base::components::island_gap(crate::base::components::style(cx)).max(1.);
        let room = columns::fits(self.tab_strip.width.get(), gap, open.len() + 1);
        let room = room && !self.areas.folded();
        let area = drop_target::target(over, &open, room, x, width);
        let places = self.tab_places();
        let from = tab.and_then(|id| self.index_of_item(id));
        if area == over {
            let own = from.is_some_and(|from| self.areas.folded() || places[from].1 == area);
            let file =
                tab.is_none() || from.is_some_and(|from| self.tabs[from].item.editor().is_some());
            let shown = self.areas.shown_in(&places, area);
            let chat = shown
                .is_some_and(|index| matches!(self.tabs[index].item, TabItem::Agent(_)) && file);
            if own || chat {
                return None;
            }
        }
        Some(TabDrop {
            zone: DropZone::Content(over),
            area,
            place: None,
            to: self.areas.landing_place(&places, area, None),
        })
    }

    /// The highlight over the content of `over` while something would land there: the whole of it,
    /// or the half a new area would take.
    pub(in crate::workspace) fn drop_highlight(
        &self,
        over: TabArea,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let drop = self
            .tab_drop
            .filter(|drop| drop.zone == DropZone::Content(over))?;
        let ui = Theme::ui(cx);
        let mark = div()
            .size_full()
            .rounded(px(RADIUS_MD))
            .border_1()
            .border_color(ui.focus_border)
            .bg(UiColors::tint(ui.accent, 0.12));
        let place = div()
            .absolute()
            .top_0()
            .bottom_0()
            .p(px(HIGHLIGHT_INSET))
            // On top of the content: what the content does with a drop waits.
            .occlude()
            .map(|place| match drop.area {
                area if area == over => place.left_0().right_0(),
                TabArea::Left => place.left_0().w(relative(0.5)),
                _ => place.right_0().w(relative(0.5)),
            });
        let id = match drop.area {
            TabArea::Left => "drop-left",
            TabArea::Center => "drop-center",
            TabArea::Right => "drop-right",
        };
        let mark = Appear::fade().apply(id, mark);
        Some(Self::accept_drops(place, cx).child(mark).into_any_element())
    }
}

/// Follows drags of one kind over `zone`; `tab` — what is dragged: a tab by its item, or a file
/// (`Some(None)`); `None` for what has no tab.
fn follow<T: 'static, E: InteractiveElement>(
    element: E,
    zone: DropZone,
    cx: &Context<Workspace>,
    tab: fn(&T) -> Option<Option<EntityId>>,
) -> E {
    element.on_drag_move(cx.listener(move |this, event: &DragMoveEvent<T>, _, cx| {
        if let Some(tab) = tab(event.drag(cx)) {
            this.drag_over(zone, tab, event.event.position, event.bounds, cx)
        }
    }))
}
