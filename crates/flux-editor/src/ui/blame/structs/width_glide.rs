use std::time::Instant;

/// The annotation column's width gliding to a new one ([`motion::SMOOTH`]): annotations turned on
/// or off, a longer author's name read — the text beside it moves over instead of jumping.
///
/// [`motion::SMOOTH`]: flux_base::motion::SMOOTH
#[derive(Clone, Copy, Default)]
pub(in crate::ui::blame) struct WidthGlide {
    pub(in crate::ui::blame) from: f32,
    pub(in crate::ui::blame) to: f32,
    pub(in crate::ui::blame) since: Option<Instant>,
}
