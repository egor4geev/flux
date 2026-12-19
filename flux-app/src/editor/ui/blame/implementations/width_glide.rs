use crate::base::motion;
use crate::editor::ui::blame::WidthGlide;

impl WidthGlide {
    /// The width now, and whether the glide has ended.
    pub(in crate::editor::ui::blame) fn at(&self) -> (f32, bool) {
        match self.since {
            Some(since) => {
                let (t, done) = motion::SMOOTH.at(since.elapsed());
                (motion::lerp(self.from, self.to, t), done)
            }
            None => (self.to, true),
        }
    }
}
