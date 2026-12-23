use gpui::{AnyElement, App, Window};

use crate::ui::landscape::Surface;

/// The landscape of `surface`, filling its parent from edge to edge under what the parent draws
/// after it; `None` — the user chose no picture. The parent is `relative()` and clips it.
pub fn landscape(_surface: Surface, _window: &mut Window, _cx: &mut App) -> Option<AnyElement> {
    None
}
