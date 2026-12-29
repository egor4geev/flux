use std::cell::Cell;

use flux_agent::EntryId;
use gpui::{AnyElement, Hsla, IntoElement, SharedString, TextLayout, TextRun};

use crate::api::Joint;
use crate::model::selection::{Drawn, Selection, Text, range_in};
use crate::ui::selection::{Collect, Registered, paint};

impl Collect {
    pub fn new(
        entry: EntryId,
        frame: u64,
        selection: Option<&Selection>,
        color: Hsla,
        drawn: Drawn,
    ) -> Self {
        let selected = selection
            .filter(|selection| selection.entry == entry && !selection.is_empty())
            .map(Selection::range);
        Self {
            entry,
            frame,
            selected,
            color,
            next: Cell::new(0),
            drawn,
        }
    }

    /// The next text of the message: its index, and `runs` (covering `text`) with the selected
    /// stretch on the selection's background.
    pub fn text(
        &self,
        text: &str,
        runs: Vec<TextRun>,
        joint: Joint,
        marker: Option<&str>,
    ) -> (usize, Vec<TextRun>) {
        let index = self.next.get();
        self.next.set(index + 1);
        {
            let mut drawn = self.drawn.borrow_mut();
            let texts = drawn.entry(self.entry).or_default();
            if texts.frame != self.frame {
                texts.frame = self.frame;
                texts.texts.clear();
                texts.clip_bottom = None;
            }
            let slot = Text {
                text: SharedString::from(text.to_string()),
                joint,
                marker: marker.map(|marker| SharedString::from(marker.to_string())),
                layout: None,
            };
            if index < texts.texts.len() {
                texts.texts[index] = slot;
            } else {
                texts.texts.push(slot);
            }
        }
        let runs = match self
            .selected
            .and_then(|(start, end)| range_in(start, end, index, text.len()))
        {
            Some(range) => paint(runs, range, self.color),
            None => runs,
        };
        (index, runs)
    }

    /// `element` (the text `index`, drawn with `layout`) leaving its layout for the mouse once it
    /// is laid out.
    pub fn wrap(&self, index: usize, layout: &TextLayout, element: AnyElement) -> AnyElement {
        Registered {
            element,
            layout: layout.clone(),
            entry: self.entry,
            frame: self.frame,
            index,
            drawn: self.drawn.clone(),
        }
        .into_any_element()
    }
}
