use std::time::Instant;

use gpui::{Bounds, EntityId, Pixels, ScrollHandle};

use crate::base::motion;
use crate::base::ui::tab_strip::{Place, State};

impl State {
    /// How far a tab is drawn from its place, gliding back to it.
    pub(in crate::base::ui::tab_strip) fn offset(&self, id: EntityId) -> f32 {
        self.moves.get(&id).map_or(0., |(offset, since)| {
            offset * (1. - motion::progress(*since, motion::SMOOTH))
        })
    }

    /// A tab laid out at `bounds` (window pixels, scrolled with the strip): its place, measured; a
    /// changed one starts a glide from where the tab was drawn. Returns how far to draw it from
    /// its place.
    pub(in crate::base::ui::tab_strip) fn measured(
        &mut self,
        id: EntityId,
        bounds: Bounds<Pixels>,
        scroll: &ScrollHandle,
    ) -> f32 {
        let origin = scroll.bounds().origin + scroll.offset();
        let place = Place {
            x: f32::from(bounds.left() - origin.x),
            y: f32::from(bounds.top() - origin.y),
            width: f32::from(bounds.size.width),
            height: f32::from(bounds.size.height),
        };
        if let Some(old) = self.places.insert(id, place)
            && (old.x - place.x).abs() > 0.5
            && motion::enabled()
            && !self.settling
        {
            let offset = old.x + self.offset(id) - place.x;
            self.moves.insert(id, (offset, Instant::now()));
        }
        self.offset(id)
    }
}
