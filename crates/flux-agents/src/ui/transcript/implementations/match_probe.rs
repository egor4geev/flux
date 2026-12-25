use flux_agent::EntryId;
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, StyledText, Window,
};

use crate::ui::transcript::{MatchLine, MatchProbe, Renderer};
use flux_base::markdown::Marks;

impl Renderer<'_> {
    /// `text` with the matches of the search marked; the current one leaves its place.
    pub(in crate::ui::transcript) fn highlighted_text(
        &self,
        id: EntryId,
        marks: &Marks,
        text: String,
    ) -> AnyElement {
        let before = marks.count.get();
        let highlights = marks.highlights(&text);
        if highlights.is_empty() {
            return text.into_any_element();
        }
        let current = marks.active.and_then(|active| {
            let (range, _) = highlights.get(active.checked_sub(before)?)?;
            Some((active, range.start))
        });
        let text = StyledText::new(text).with_highlights(highlights);
        match current {
            Some((active, at)) => MatchProbe {
                layout: text.layout().clone(),
                text: text.into_any_element(),
                at,
                of: (id, active),
                line: self.state.match_line.clone(),
            }
            .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl IntoElement for MatchProbe {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

/// The text itself, in the layout as if it stood alone.
impl Element for MatchProbe {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.text.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.text.prepaint(window, cx);
        if let Some(at) = self.layout.position_for_index(self.at) {
            self.line.set(Some(MatchLine {
                of: self.of,
                top: f32::from(at.y),
                height: f32::from(self.layout.line_height()),
            }));
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.text.paint(window, cx);
    }
}
