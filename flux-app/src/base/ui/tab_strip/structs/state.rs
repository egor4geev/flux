use std::collections::HashMap;
use std::time::Instant;

use gpui::EntityId;

use crate::base::ui::tab_strip::{Face, Ghost, Glide, Place, ScrollGlide};

#[derive(Default)]
pub(in crate::base::ui::tab_strip) struct State {
    /// The tabs of the last frame, in order, with the looks of their ghosts.
    pub(in crate::base::ui::tab_strip) tabs: Vec<(EntityId, Face)>,
    /// Where each tab was laid out, measured in the last frame (this one, once measured).
    pub(in crate::base::ui::tab_strip) places: HashMap<EntityId, Place>,
    /// Tabs gliding into new places: the offset they started at, since when.
    pub(in crate::base::ui::tab_strip) moves: HashMap<EntityId, (f32, Instant)>,
    /// Tabs just opened, popping in: since when.
    pub(in crate::base::ui::tab_strip) opened: HashMap<EntityId, Instant>,
    pub(in crate::base::ui::tab_strip) ghosts: Vec<Ghost>,
    /// The highlight: whose, and its glide (left edge, width).
    pub(in crate::base::ui::tab_strip) pill: Option<(EntityId, Glide<(f32, f32)>)>,
    /// The marker of where a dragged tab would land: its glide (its middle).
    pub(in crate::base::ui::tab_strip) marker: Option<Glide<f32>>,
    /// A tab to scroll into view, asked for since the last frame.
    pub(in crate::base::ui::tab_strip) reveal: Option<usize>,
    pub(in crate::base::ui::tab_strip) scrolling: Option<ScrollGlide>,
    /// A drop asked the next frame to take the tabs where they are ([`TabStrip::settle`](crate::base::ui::tab_strip::structs::tab_strip::TabStrip::settle)).
    pub(in crate::base::ui::tab_strip) settle: bool,
    /// This frame takes the tabs where they are: nothing glides or pops in.
    pub(in crate::base::ui::tab_strip) settling: bool,
}
