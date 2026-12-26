use crate::model::progress::StripLayout;

/// Width above which inline question buttons and full labels fit on one line.
const WIDE_THRESHOLD: f32 = 600.;

/// Width below which step dashes shrink and the side counter hides.
const COMPACT_THRESHOLD: f32 = 470.;

impl StripLayout {
    /// Responsive tier for a strip of `width` logical pixels.
    pub fn for_width(width: f32) -> Self {
        if width > WIDE_THRESHOLD {
            Self::Wide
        } else if width > COMPACT_THRESHOLD {
            Self::Medium
        } else {
            Self::Compact
        }
    }
}
