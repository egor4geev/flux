use crate::terminal::ui::view::ScrollGlide;

impl ScrollGlide {
    /// Where the screen is now, in lines back.
    pub(in crate::terminal::ui::view) fn position(&self) -> f32 {
        let (t, done) = crate::base::motion::SCROLL.at(self.since.elapsed());
        if done {
            self.to as f32
        } else {
            crate::base::motion::lerp(self.from, self.to as f32, t)
        }
    }
}
