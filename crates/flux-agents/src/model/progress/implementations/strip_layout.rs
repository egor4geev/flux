use crate::model::progress::StripLayout;

/// Width above which inline question buttons and full labels fit on one line.
const WIDE_THRESHOLD: f32 = 600.;

/// Width below which step dashes shrink and the side counter hides.
const COMPACT_THRESHOLD: f32 = 470.;

/// The mark, the chevron and the paddings of the strip's line.
const FRAME_WIDTH: f32 = 90.;
/// A dash of a step with its gap, and what the running one takes more, with the gap after them.
const DASH_WIDTH: f32 = 18.;
const RUNNING_DASH_EXTRA: f32 = 20.;
/// The padding, the border and the gap of a button.
const BUTTON_FRAME: f32 = 27.;

impl StripLayout {
    /// Whether a question and all its answers fit in the line of a strip of `width`, whole: else
    /// the line would hide a part of the question or push an answer off its edge.
    pub fn question_fits(width: f32, steps: usize, question: f32, answers: &[f32]) -> bool {
        let dashes = match steps {
            0 | 1 => 0.,
            steps => steps as f32 * DASH_WIDTH + RUNNING_DASH_EXTRA,
        };
        let buttons: f32 = answers.iter().map(|label| label + BUTTON_FRAME).sum();
        Self::for_width(width) == Self::Wide && FRAME_WIDTH + dashes + question + buttons <= width
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_is_on_the_line_only_whole() {
        // «Which color?» with Red, Green, Blue.
        assert!(StripLayout::question_fits(720., 3, 150., &[25., 38., 28.]));
        // Three answers of about 32 letters, or a question of two lines.
        assert!(!StripLayout::question_fits(
            720.,
            3,
            150.,
            &[230., 240., 225.]
        ));
        assert!(!StripLayout::question_fits(720., 0, 700., &[20., 25.]));
        // The steps take their part.
        assert!(StripLayout::question_fits(720., 0, 400., &[60., 60.]));
        assert!(!StripLayout::question_fits(720., 12, 400., &[60., 60.]));
        // A narrow strip folds the answers anyway.
        assert!(!StripLayout::question_fits(540., 0, 100., &[25.]));
    }
}
