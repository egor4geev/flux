use std::time::Instant;

use crate::base::model::motion::{HeightGlide, SMOOTH, enabled, lerp};

impl HeightGlide {
    /// The box's height now (`None` before the content was measured), and whether it still glides.
    pub(in crate::base) fn current(&self) -> (Option<f32>, bool) {
        let Some(to) = self.to else {
            return (None, false);
        };
        match self.since {
            Some(since) => {
                let (t, done) = SMOOTH.at(since.elapsed());
                if done {
                    (Some(to), false)
                } else {
                    (Some(lerp(self.from, to, t)), true)
                }
            }
            None => (Some(to), false),
        }
    }

    /// The content measured `natural` high: glide there from where the box is.
    pub(in crate::base) fn measured(&mut self, natural: f32) -> bool {
        match self.to {
            Some(to) if (to - natural).abs() < 0.5 => false,
            Some(_) if enabled() => {
                let (current, _) = self.current();
                self.from = current.unwrap_or(natural);
                self.to = Some(natural);
                self.since = Some(Instant::now());
                true
            }
            _ => {
                *self = HeightGlide {
                    from: natural,
                    to: Some(natural),
                    since: None,
                };
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_measurement_sets_height_without_a_glide() {
        let mut glide = HeightGlide::default();
        assert_eq!(glide.current(), (None, false));
        assert!(!glide.measured(48.));
        assert!(!glide.measured(48.25));
        assert_eq!(glide.current(), (Some(48.), false));
    }
}
