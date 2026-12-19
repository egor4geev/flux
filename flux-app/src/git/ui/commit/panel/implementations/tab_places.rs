use std::rc::Rc;

use gpui::canvas;
use gpui::prelude::*;

use crate::git::ui::commit::panel::{CommitTab, TabPlaces};

impl TabPlaces {
    fn slot(tab: CommitTab) -> usize {
        match tab {
            CommitTab::Commit => 0,
            CommitTab::Stash => 1,
        }
    }

    /// The place of `tab`, once it has been drawn.
    pub(in crate::git::ui::commit::panel) fn get(&self, tab: CommitTab) -> Option<(f32, f32)> {
        self.places.get()[Self::slot(tab)]
    }

    /// The bar's first child: measures where the bar is, before its tabs.
    pub(in crate::git::ui::commit::panel) fn measure_origin(self: &Rc<Self>) -> impl IntoElement {
        let places = self.clone();
        canvas(
            move |bounds, _, _| places.origin.set(bounds.origin),
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// A child of each tab: measures its place.
    pub(in crate::git::ui::commit::panel) fn measure(
        self: &Rc<Self>,
        tab: CommitTab,
    ) -> impl IntoElement {
        let places = self.clone();
        canvas(
            move |bounds, window, _| {
                let place = (
                    f32::from(bounds.origin.x - places.origin.get().x),
                    f32::from(bounds.size.width),
                );
                let mut all = places.places.get();
                if all[Self::slot(tab)] != Some(place) {
                    all[Self::slot(tab)] = Some(place);
                    places.places.set(all);
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}
