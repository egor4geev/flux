use gpui::{
    AnyElement, App, Bounds, Element, ElementId, Entity, EntityId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, Window,
};

use crate::Editor;
use crate::ui::element::Shown;

impl Shown {
    /// `child` draws `editor` for `host`; `None` — in the editor's own tab.
    pub fn new(editor: Entity<Editor>, host: Option<EntityId>, child: AnyElement) -> Self {
        Self {
            editor,
            host,
            child,
        }
    }

    fn within<R>(
        &mut self,
        window: &mut Window,
        cx: &mut App,
        f: impl FnOnce(&mut AnyElement, &mut Window, &mut App) -> R,
    ) -> R {
        let host = self.host;
        let was = self.editor.update(cx, |editor, _| editor.draw_for(host));
        let result = f(&mut self.child, window, cx);
        self.editor.update(cx, |editor, _| editor.drawn_for(was));
        result
    }
}

impl IntoElement for Shown {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Shown {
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
        let layout = self.within(window, cx, |child, window, cx| {
            child.request_layout(window, cx)
        });
        (layout, ())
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
        let host = self.host;
        self.editor.update(cx, |editor, _| editor.seen_by(host));
        self.within(window, cx, |child, window, cx| {
            child.prepaint(window, cx);
        });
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
        if self.editor.update(cx, |editor, _| editor.settle_views()) {
            let editor = self.editor.clone();
            window.on_next_frame(move |_, cx| editor.update(cx, |_, cx| cx.notify()));
        }
        self.within(window, cx, |child, window, cx| child.paint(window, cx));
    }
}
