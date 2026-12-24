use crate::model::composer::{FooterFit, FooterWords};

/// A character of a label, on average; a Cyrillic one is wider than a Latin one.
const CHAR: f32 = 7.2;
/// A choice without its label: the padding and the icon.
const CHOICE: f32 = 34.;
const CHEVRON: f32 = 17.;
const ICON_GAP: f32 = 6.;
/// The attach button and the context ring.
const FIXED: f32 = 28. + 24.;
const PERCENT: f32 = 30.;
const BUTTON: f32 = 35.;

impl FooterFit {
    const FULL: FooterFit = FooterFit {
        agent: true,
        model: true,
        version: true,
        effort: true,
        mode: true,
        percent: true,
        chevrons: true,
    };

    /// What fits in `width`: labels go first, the least needed one before the others; every
    /// choice stays reachable by its icon. Bypass permissions loses its name last.
    pub(crate) fn new(width: f32, words: &FooterWords) -> Self {
        type Step = fn(&mut FooterFit);
        let percent: Step = |fit| fit.percent = false;
        let agent: Step = |fit| fit.agent = false;
        let effort: Step = |fit| fit.effort = false;
        let mode: Step = |fit| fit.mode = false;
        let version: Step = |fit| fit.version = false;
        let chevrons: Step = |fit| fit.chevrons = false;
        let model: Step = |fit| fit.model = false;
        let order = match words.danger {
            true => [percent, agent, effort, version, chevrons, model, mode],
            false => [percent, agent, effort, mode, version, chevrons, model],
        };
        let mut fit = Self::FULL;
        for step in order {
            if fit.needs(words) <= width {
                break;
            }
            step(&mut fit);
        }
        fit
    }

    /// The model's label: "Opus 5.5 · High", shorter as the row gets narrower.
    fn model_chars(self, words: &FooterWords) -> usize {
        let name = match (self.model, self.version) {
            (false, _) => return 0,
            (true, true) => words.model,
            (true, false) => words.family,
        };
        match self.effort && words.effort > 0 {
            true => name + words.effort + 3,
            false => name,
        }
    }

    fn needs(self, words: &FooterWords) -> f32 {
        let choice = |chars: usize| {
            let label = match chars {
                0 => 0.,
                chars => ICON_GAP + chars as f32 * CHAR,
            };
            CHOICE + label + if self.chevrons { CHEVRON } else { 0. }
        };
        let shown = |chars: Option<usize>, on: bool| {
            chars.map_or(0., |chars| choice(if on { chars } else { 0 }))
        };
        let percent = if self.percent && words.percent {
            PERCENT
        } else {
            0.
        };
        FIXED
            + shown(words.agent, self.agent)
            + choice(self.model_chars(words))
            + shown(words.mode, self.mode)
            + percent
            + words.buttons as f32 * BUTTON
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: FooterWords = FooterWords {
        agent: Some(6),
        model: 8,
        family: 4,
        effort: 7,
        mode: Some(10),
        danger: false,
        percent: true,
        buttons: 1,
    };

    #[test]
    fn a_wide_row_shows_everything() {
        assert_eq!(FooterFit::new(720., &WORDS), FooterFit::FULL);
    }

    #[test]
    fn labels_go_one_by_one_as_the_row_narrows() {
        let mut shown = Vec::new();
        for width in (150..720).rev() {
            let fit = FooterFit::new(width as f32, &WORDS);
            let labels = [
                fit.percent,
                fit.agent,
                fit.effort,
                fit.mode,
                fit.version,
                fit.chevrons,
                fit.model,
            ];
            let count = labels.iter().filter(|on| **on).count();
            if shown.last() != Some(&count) {
                shown.push(count);
            }
            // Never one after a less needed one stayed.
            assert!(labels.windows(2).all(|pair| pair[1] || !pair[0]), "{fit:?}");
        }
        assert_eq!(shown, [7, 6, 5, 4, 3, 2, 1, 0]);
    }

    #[test]
    fn a_dangerous_mode_keeps_its_name_longest() {
        let words = FooterWords {
            danger: true,
            agent: None,
            ..WORDS
        };
        let narrow = FooterFit::new(290., &words);
        assert!(narrow.mode && !narrow.version && !narrow.effort);
        assert!(
            !FooterFit::new(
                290.,
                &FooterWords {
                    danger: false,
                    ..words
                }
            )
            .mode
        );
    }

    #[test]
    fn the_narrowest_column_still_fits_a_model() {
        // A 260-point column: the row is about 215 points wide.
        let words = FooterWords {
            agent: None,
            ..WORDS
        };
        let fit = FooterFit::new(215., &words);
        assert!(fit.model && fit.needs(&words) <= 215., "{fit:?}");
        // Send and Stop side by side: the model keeps its icon, not a stub of its name.
        let both = FooterWords {
            buttons: 2,
            ..words
        };
        let fit = FooterFit::new(215., &both);
        assert!(!fit.model && fit.needs(&both) <= 215., "{fit:?}");
    }
}
