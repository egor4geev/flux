use gpui::AnyElement;

/// The strips as drawn: `None` — a side without buttons, which takes no room.
pub struct StripViews {
    pub left: Option<AnyElement>,
    pub right: Option<AnyElement>,
    /// The places the sides without buttons offer while one is dragged, over the islands.
    pub vacant: Vec<AnyElement>,
}
