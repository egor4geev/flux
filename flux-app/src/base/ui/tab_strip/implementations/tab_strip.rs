use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, ContentMask, EntityId, IntoElement, ScrollHandle, Window, actions, canvas,
    div, point, px, size,
};

use crate::base::motion;
use crate::base::theme::UiColors;
use crate::base::ui::tab_strip::{
    Face, Ghost, Glide, Place, Room, ScrollGlide, Slot, State, TabStrip,
};

// The next and previous tab of a strip: the editor's tabs, the terminal panel, the Git window.
// The `workspace` namespace keeps their names for the keymaps.
actions!(workspace, [NextTab, PrevTab]);

/// How far the tabs part where a dragged tab would land.
const ROOM: f32 = 22.;

impl TabStrip {
    pub fn new(scroll: ScrollHandle) -> Self {
        Self {
            state: Default::default(),
            scroll,
        }
    }

    /// Before the tabs are drawn, with the tabs in order and the looks of their ghosts: new tabs
    /// pop in; those gone since the last frame leave as ghosts where they were; a tab asked to be
    /// revealed is scrolled to.
    pub fn prepare(&self, tabs: Vec<(EntityId, Face)>, window: &Window) {
        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        let now = Instant::now();
        let on = motion::enabled();
        state.settling = std::mem::take(&mut state.settle);
        if state.settling {
            state.moves.clear();
            state.opened.clear();
            state.pill = None;
            state.marker = None;
        }
        let ids: Vec<EntityId> = tabs.iter().map(|(id, _)| *id).collect();
        for (id, face) in state.tabs.drain(..) {
            if ids.contains(&id) || !on {
                continue;
            }
            if let Some(place) = state.places.get(&id).copied() {
                state.ghosts.push(Ghost {
                    id,
                    place,
                    face,
                    leaving: motion::Leaving::new(()),
                });
            }
        }
        let known: Vec<EntityId> = state.places.keys().copied().collect();
        for id in &ids {
            if on && !state.settling && !known.contains(id) {
                state.opened.entry(*id).or_insert(now);
            }
        }
        state.places.retain(|id, _| ids.contains(id));
        state
            .ghosts
            .retain(|ghost| !ghost.leaving.done() && !ids.contains(&ghost.id));
        state
            .moves
            .retain(|id, (_, since)| ids.contains(id) && motion::running(*since, motion::SMOOTH));
        state
            .opened
            .retain(|id, since| ids.contains(id) && motion::running(*since, motion::POP));
        state.tabs = tabs;
        self.scroll_step(state, window);
        if !state.moves.is_empty() || !state.opened.is_empty() || !state.ghosts.is_empty() {
            window.request_animation_frame();
        }
    }

    /// A tab was dropped on the strip (moved along it, or brought from another): the next frame
    /// shows the tabs where they landed — the hand put them there, nothing glides or pops in.
    pub fn settle(&self) {
        self.state.borrow_mut().settle = true;
    }

    /// The strip is gone (the start screen in its place): it forgets its tabs — the next ones pop
    /// in, the old ones leave no ghosts.
    pub fn clear(&self) {
        let mut state = self.state.borrow_mut();
        if !state.tabs.is_empty() || !state.places.is_empty() || !state.ghosts.is_empty() {
            *state = State::default();
        }
    }

    /// Scrolls the strip to show the tab at `index` (when it becomes active): gliding there on
    /// [`motion::SCROLL`] — at once in the strip's first frame or with animations off.
    pub fn reveal(&self, index: usize) {
        self.state.borrow_mut().reveal = Some(index);
    }

    /// A pending reveal starts its glide (from the last frame's layout); a running one moves on.
    fn scroll_step(&self, state: &mut State, window: &Window) {
        let scroll = &self.scroll;
        if let Some(index) = state.reveal.take() {
            let strip = scroll.bounds();
            match scroll.bounds_for_item(index) {
                // Laid out before (and drawn): glide to it.
                Some(tab) if strip.size.width > px(0.) && motion::enabled() => {
                    let offset = scroll.offset();
                    let target = if tab.left() + offset.x < strip.left() {
                        strip.left() - tab.left()
                    } else if tab.right() + offset.x > strip.right() {
                        strip.right() - tab.right()
                    } else {
                        offset.x
                    };
                    state.scrolling = ((target - offset.x).abs() > px(0.5)).then(|| ScrollGlide {
                        from: offset.x,
                        to: target,
                        since: Instant::now(),
                        last: offset.x,
                    });
                }
                // New, or the strip's first frame: gpui shows it in this frame's layout.
                _ => {
                    state.scrolling = None;
                    scroll.scroll_to_item(index);
                }
            }
        }
        let Some(glide) = &mut state.scrolling else {
            return;
        };
        let offset = scroll.offset();
        if (offset.x - glide.last).abs() > px(0.5) {
            // Scrolled by hand meanwhile: the hand wins.
            state.scrolling = None;
            return;
        }
        let (t, done) = motion::SCROLL.at(glide.since.elapsed());
        let x = if done {
            glide.to
        } else {
            glide.from + (glide.to - glide.from) * t
        };
        scroll.set_offset(point(x, offset.y));
        glide.last = x;
        if done {
            state.scrolling = None;
        } else {
            window.request_animation_frame();
        }
    }

    /// A tab of the strip (one element per tab: the scroll handle counts them): measured after
    /// layout and drawn gliding from where it was; popping in when new; with `room` before or
    /// after it while a dragged tab would land there.
    pub fn tab(&self, id: EntityId, room: Room, tab: impl IntoElement) -> AnyElement {
        let state = self.state.borrow();
        let slot = div()
            .flex_none()
            .when(room == Room::Before, |slot| slot.ml(px(ROOM)))
            .when(room == Room::After, |slot| slot.mr(px(ROOM)))
            .child(tab);
        let slot = match state.opened.get(&id) {
            Some(since) => {
                motion::Appear::pop((0.5, 0.5)).style(slot, motion::progress(*since, motion::POP))
            }
            None => slot,
        };
        Slot {
            id,
            state: self.state.clone(),
            scroll: self.scroll.clone(),
            element: Some(slot.into_any_element()),
        }
        .into_any_element()
    }

    /// The closed tabs fading out where they were, taking no input — after the tabs, in the
    /// scrolling row (absolute: they don't count as its items).
    pub fn ghosts(&self, window: &Window) -> Vec<AnyElement> {
        let state = self.state.borrow();
        state
            .ghosts
            .iter()
            .map(|ghost| {
                let Place {
                    x,
                    y,
                    width,
                    height,
                } = ghost.place;
                let progress = ghost.leaving.progress(window);
                let shell = div()
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(width))
                    .h(px(height))
                    .overflow_hidden()
                    .child((ghost.face)());
                motion::inert(motion::leaving_style(shell, progress, (0.5, 0.5))).into_any_element()
            })
            .collect()
    }

    /// Behind the tabs (put it before the scrolling row): paints the highlight under the active
    /// tab `active` — gliding to it, or riding along with it while it glides into a new place — and,
    /// while a tab is dragged over the strip, the marker where it would land (`drop`, an insertion
    /// point among the tabs), gliding from slot to slot.
    pub fn highlight(
        &self,
        active: Option<EntityId>,
        drop: Option<usize>,
        radius: f32,
        ui: UiColors,
    ) -> impl IntoElement + use<> {
        let (state, scroll) = (self.state.clone(), self.scroll.clone());
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let mut state = state.borrow_mut();
                let strip = scroll.bounds();
                let origin = strip.origin + scroll.offset();
                let pill = active.and_then(|id| Some((id, *state.places.get(&id)?)));
                let quads = paint_pill(&mut state, pill, window).map(|(x, place, width)| {
                    gpui::quad(
                        Bounds::new(
                            point(origin.x + px(x), origin.y + px(place.y)),
                            size(px(width), px(place.height)),
                        ),
                        px(radius),
                        ui.pressed,
                        px(1.),
                        ui.island_border,
                        gpui::BorderStyle::Solid,
                    )
                });
                let marker =
                    drop.and_then(|drop| marker_place(&state, drop))
                        .map(|(middle, place)| {
                            let middle = state
                                .marker
                                .get_or_insert_with(|| Glide::new(middle))
                                .toward(middle, window);
                            gpui::fill(
                                Bounds::new(
                                    point(origin.x + px(middle - 1.), origin.y + px(place.y + 3.)),
                                    size(px(2.), px((place.height - 6.).max(0.))),
                                ),
                                ui.accent,
                            )
                            .corner_radii(px(1.))
                        });
                if marker.is_none() {
                    state.marker = None;
                }
                window.with_content_mask(Some(ContentMask { bounds: strip }), |window| {
                    if let Some(quad) = quads {
                        window.paint_quad(quad);
                    }
                    if let Some(marker) = marker {
                        window.paint_quad(marker);
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }
}

/// The highlight's left edge, the place it is under, and its width — or none without an active
/// tab laid out.
fn paint_pill(
    state: &mut State,
    active: Option<(EntityId, Place)>,
    window: &Window,
) -> Option<(f32, Place, f32)> {
    let Some((id, place)) = active else {
        state.pill = None;
        return None;
    };
    let target = (place.x, place.width);
    let moving = state.offset(id);
    match &mut state.pill {
        // The same tab gliding into a new place: the highlight rides along with it.
        Some((owner, glide)) if *owner == id && moving != 0. => {
            *glide = Glide::new(target);
            Some((target.0 + moving, place, target.1))
        }
        Some((owner, glide)) => {
            *owner = id;
            let (x, width) = glide.toward(target, window);
            Some((x, place, width))
        }
        None => {
            state.pill = Some((id, Glide::new(target)));
            Some((target.0, place, target.1))
        }
    }
}

/// The middle of the room a dragged tab would land in (`drop`, an insertion point), and the place
/// of the tab next to it — as laid out, where the gliding tabs end up.
fn marker_place(state: &State, drop: usize) -> Option<(f32, Place)> {
    let ids: Vec<EntityId> = state.tabs.iter().map(|(id, _)| *id).collect();
    match ids.get(drop) {
        Some(id) => {
            let place = *state.places.get(id)?;
            Some((place.x - ROOM / 2., place))
        }
        None => {
            let place = *state.places.get(ids.last()?)?;
            Some((place.x + place.width + ROOM / 2., place))
        }
    }
}
