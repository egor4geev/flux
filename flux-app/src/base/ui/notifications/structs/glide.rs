use gpui::{AnyElement, ElementId};

/// A card gliding to the place the layout gives it (FLIP): when the stack changes under it — a
/// card comes in at the bottom, one has gone — it moves from where it was drawn to its new place
/// ([`motion::SMOOTH`](crate::base::motion::SMOOTH)) instead of jumping there. Its place is measured from the window's bottom
/// edge, which the stack hangs from: resizing the window moves nothing. The shift is applied when
/// the card is placed, so the mouse finds it where it is drawn.
pub(in crate::base::ui::notifications) struct Glide {
    pub(in crate::base::ui::notifications) id: ElementId,
    pub(in crate::base::ui::notifications) child: Option<AnyElement>,
}
