use gpui::{
    App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId,
    Pixels, Window, px,
};

use crate::model::transcript::{MAIL_PREVIEW_LINES, collapsed_height_for_text_boxes};
use crate::ui::transcript::{MailBody, MailMeasure};
use flux_base::selection;

impl IntoElement for MailBody {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for MailBody {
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
        (self.element.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.element.prepaint(window, cx);
        let clip_bottom = self.clip_height.map(|height| bounds.top() + height);
        selection::set_clip_bottom(&self.drawn, self.entry_id, self.frame, clip_bottom);
        if bounds.size.width <= px(1.) {
            return;
        }
        let boxes = selection::text_boxes(&self.drawn, self.entry_id, self.frame);
        let measured_height =
            collapsed_height_for_text_boxes(&boxes, f32::from(bounds.top()), MAIL_PREVIEW_LINES)
                .map(px);
        let next = MailMeasure {
            text_len: self.text_len,
            collapsed_height: measured_height,
        };
        let needs_redraw = needs_remeasure_redraw(
            self.expanded,
            self.rendered_collapsible,
            self.clip_height,
            measured_height,
        );
        self.measure.borrow_mut().insert(self.entry_id, next);
        if needs_redraw && !self.remeasured.replace(true) {
            let chat = self.chat.clone();
            let remeasured = self.remeasured.clone();
            cx.defer(move |cx| {
                remeasured.set(false);
                chat.update(cx, |chat, cx| {
                    chat.shown_transcript_mut().invalidate();
                    cx.notify();
                })
                .ok();
            });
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
        self.element.paint(window, cx);
    }
}

fn needs_remeasure_redraw(
    expanded: bool,
    rendered_collapsible: bool,
    rendered_clip: Option<Pixels>,
    measured_clip: Option<Pixels>,
) -> bool {
    if measured_clip.is_some() != rendered_collapsible {
        return true;
    }
    if expanded {
        return false;
    }
    match (rendered_clip, measured_clip) {
        (Some(a), Some(b)) => (f32::from(a) - f32::from(b)).abs() > 0.5,
        (None, None) => false,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remeasure_redraw_converges_without_looping() {
        assert!(!needs_remeasure_redraw(false, false, None, None));
        assert!(needs_remeasure_redraw(false, false, None, Some(px(220.))));
        assert!(!needs_remeasure_redraw(
            false,
            true,
            Some(px(220.)),
            Some(px(220.))
        ));
        assert!(needs_remeasure_redraw(
            false,
            true,
            Some(px(220.)),
            Some(px(265.))
        ));
        assert!(!needs_remeasure_redraw(true, true, None, Some(px(220.))));
        assert!(needs_remeasure_redraw(true, true, None, None));
    }
}
