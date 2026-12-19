use std::time::Instant;

pub(in crate::base::ui::motion) struct Turn<K> {
    pub(in crate::base::ui::motion) key: K,
    pub(in crate::base::ui::motion) since: Instant,
    /// How open the chevron was when it started turning (0 closed, 1 open).
    pub(in crate::base::ui::motion) from: f32,
}
