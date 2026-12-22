use std::time::Instant;

/// A value gliding to its target on [`motion::SMOOTH`](crate::motion::SMOOTH): from, to, since when.
pub(in crate::ui::tab_strip) struct Glide<T> {
    pub(in crate::ui::tab_strip) from: T,
    pub(in crate::ui::tab_strip) to: T,
    pub(in crate::ui::tab_strip) since: Instant,
}
