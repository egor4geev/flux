//! The current match of the search comes into sight itself, not only the item with it: a long
//! answer or a run of steps is taller than the view.

use gpui::px;

use crate::ui::transcript::{GlideTo, MatchLine, MatchSeek, TranscriptState};
use flux_base::selection;

/// Room over the match: the search bar lies over the conversation.
const ROOM_ABOVE: f32 = 72.;
/// Room under it.
const ROOM_BELOW: f32 = 32.;
/// How many draws a match may take to get its place.
const TRIES: u8 = 6;

impl TranscriptState {
    /// The item with the current match was just brought into sight: the match itself comes next.
    pub(in crate::ui::transcript) fn seek_match(&mut self, glide: bool) {
        self.seek = Some(MatchSeek {
            frame: self.frame.get(),
            glide,
            tries: TRIES,
        });
    }

    /// Brings the current match into sight, once its item stands still and has been drawn there.
    pub(in crate::ui::transcript) fn settle_match(&mut self) {
        let Some(seek) = self.seek else {
            return;
        };
        if self.glide.get().is_some() {
            // Its last step is drawn in the next draw: the one after it measures.
            let frame = self.frame.get() + 1;
            self.seek = Some(MatchSeek { frame, ..seek });
            return;
        }
        if self.frame.get() <= seek.frame {
            return;
        }
        let Some(line) = self.current_line() else {
            self.seek = seek
                .tries
                .checked_sub(1)
                .map(|tries| MatchSeek { tries, ..seek });
            return;
        };
        self.seek = None;
        let view = self.list.viewport_bounds();
        let by = into_sight(
            (line.top, line.top + line.height),
            (f32::from(view.top()), f32::from(view.bottom())),
        );
        let from = self.view_top();
        let end = f32::from(self.list.max_offset_for_scrollbar().height).max(0.);
        let target = (from + by).clamp(0., end);
        if (target - from).abs() < 1. {
            return;
        }
        self.list.scroll_by(px(target - self.list_top()));
        if seek.glide {
            let to = self.list.logical_scroll_top();
            self.glide_from(GlideTo::Place(to.item_ix, to.offset_in_item), from, target);
        }
    }

    /// Whether the item `index` was drawn in the view, at least a part of it.
    pub(in crate::ui::transcript) fn in_view(&self, index: usize) -> bool {
        // At the end the list has no place of its own to tell the items' bounds from.
        let pinned = self.at_bottom();
        if pinned {
            self.list.scroll_by(px(self.view_top() - self.list_top()));
        }
        let view = self.list.viewport_bounds();
        let seen = self
            .list
            .bounds_for_item(index)
            .is_some_and(|item| item.bottom() > view.top() && item.top() < view.bottom());
        if pinned {
            self.place(GlideTo::End, 0.);
        }
        seen
    }

    /// Where the current match was last drawn: in a text of a message, or in a step's line.
    fn current_line(&self) -> Option<MatchLine> {
        let search = self.search.as_ref()?;
        let of = search.current?;
        self.match_line
            .get()
            .filter(|line| line.of == of)
            .or_else(|| {
                let (top, height) = selection::match_line(&self.drawn, of.0, &search.needle, of.1)?;
                Some(MatchLine {
                    of,
                    top: f32::from(top),
                    height: f32::from(height),
                })
            })
    }
}

/// How far down the view goes (up when negative) for `line` to be in sight with some room around:
/// not at all when it already is. Both are the top and the bottom, in the window.
fn into_sight(line: (f32, f32), view: (f32, f32)) -> f32 {
    // A low view (an area under a tall field) gives up most of the room.
    let third = (view.1 - view.0).max(0.) / 3.;
    let (first, last) = (
        view.0 + ROOM_ABOVE.min(third),
        view.1 - ROOM_BELOW.min(third),
    );
    if line.0 < first {
        line.0 - first
    } else if line.1 > last {
        // A line taller than what is left shows its top.
        (line.1 - last).min(line.0 - first).max(0.)
    } else {
        0.
    }
}

#[test]
fn a_match_out_of_sight_moves_the_view_just_enough() {
    let view = (100., 700.);
    // In sight: the view stays.
    assert_eq!(into_sight((300., 320.), view), 0.);
    // Above, or under the search bar: down from it.
    assert_eq!(into_sight((-400., -380.), view), -572.);
    assert_eq!(into_sight((110., 130.), view), -62.);
    // Below.
    assert_eq!(into_sight((900., 920.), view), 252.);
    // Hardly any view at all: the line's top wins.
    assert_eq!(into_sight((150., 170.), (100., 130.)), 40.);
}
