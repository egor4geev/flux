use std::time::Instant;

/// How the list's height changes ([`Picker::height_key`](crate::base::ui::picker::structs::picker::Picker::height_key)).
#[derive(Default)]
pub(in crate::base::ui::picker) struct ListHeight {
    /// The height the list was last given.
    pub(in crate::base::ui::picker) target: Option<f32>,
    /// The query it was given for.
    pub(in crate::base::ui::picker) query: String,
    /// When the query last changed.
    pub(in crate::base::ui::picker) typed: Option<Instant>,
    /// The key of the height's glide: a new one starts it over at its target — a jump.
    pub(in crate::base::ui::picker) key: usize,
}
