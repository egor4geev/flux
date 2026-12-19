use std::time::Instant;

/// The annotation column's width gliding to a new one ([`motion::SMOOTH`]): annotations turned on
/// or off, a longer author's name read — the text beside it moves over instead of jumping.
///
/// [`motion::SMOOTH`]: crate::base::motion::SMOOTH
#[derive(Clone, Copy, Default)]
pub(in crate::editor::ui::blame) struct WidthGlide {
    pub(in crate::editor::ui::blame) from: f32,
    pub(in crate::editor::ui::blame) to: f32,
    pub(in crate::editor::ui::blame) since: Option<Instant>,
}
