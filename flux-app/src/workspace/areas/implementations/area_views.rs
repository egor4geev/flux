use gpui::ScrollHandle;

use crate::base::tab_strip::TabStrip;
use crate::workspace::areas::implementations::tab_areas::{COLUMNS, column};
use crate::workspace::areas::{AreaStrip, AreaViews, TabArea};

impl AreaViews {
    pub(in crate::workspace) fn new() -> Self {
        let strip = |_| {
            let scroll = ScrollHandle::new();
            AreaStrip {
                motion: TabStrip::new(scroll.clone()),
                scroll,
                views: Default::default(),
            }
        };
        Self {
            strips: COLUMNS.map(strip),
            width: Default::default(),
            resizing: None,
        }
    }

    pub(in crate::workspace) fn of(&self, area: TabArea) -> &AreaStrip {
        &self.strips[column(area)]
    }

    /// No strip is drawn (the start screen in their place): the next tabs pop in.
    pub(in crate::workspace) fn clear(&self) {
        self.clear_but(&[]);
    }

    /// The strips of the areas that are gone forget their tabs: opened again, they show no ghosts.
    pub(in crate::workspace) fn clear_but(&self, drawn: &[TabArea]) {
        for area in COLUMNS {
            if !drawn.contains(&area) {
                self.of(area).motion.clear();
            }
        }
    }
}
