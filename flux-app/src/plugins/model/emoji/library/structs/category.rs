/// A category of the panel: its emoji in the table's order.
#[derive(Debug)]
pub struct Category {
    /// In English, for `tr`: "Smileys & People".
    pub title: &'static str,
    /// The emoji standing for it in the panel's strip.
    pub icon: &'static str,
    pub(in crate::plugins::model::emoji) start: usize,
    pub(in crate::plugins::model::emoji) end: usize,
}
