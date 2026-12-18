use gpui::{AnyView, Corner, FocusHandle, Pixels, Point, Subscription};

use crate::workspace::enums::modal_kind::ModalKind;

/// Overlay window. It closes by itself (`DismissEvent`: Esc, making a choice) or when the same
/// window is invoked again; focus returns to where it was before opening. How else it goes depends
/// on its [`ModalKind`].
pub(in crate::workspace) struct Modal {
    pub(in crate::workspace) view: AnyView,
    pub(in crate::workspace) kind: ModalKind,
    pub(in crate::workspace) focus_handle: FocusHandle,
    pub(in crate::workspace) previous_focus: Option<FocusHandle>,
    /// Shown at this window point (rename, under its symbol) instead of the top center.
    pub(in crate::workspace) anchor: Option<Point<Pixels>>,
    /// The overlay's corner at `anchor`: its top left (under a symbol) or its bottom left (above
    /// a status bar item, part 10.3).
    pub(in crate::workspace) anchor_corner: Corner,
    pub(in crate::workspace) _subscriptions: Vec<Subscription>,
}
