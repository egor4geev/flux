use crate::base::motion;
use crate::media::ui::image_view::ZoomGlide;

impl ZoomGlide {
    /// The scale now, and whether the glide has ended (at once with animations off). The scale
    /// moves evenly in ratio: each part of the way looks as large as the last.
    pub(in crate::media::ui::image_view) fn at(&self) -> (f32, bool) {
        let (t, done) = motion::SMOOTH.at(self.since.elapsed());
        if done {
            (self.to, true)
        } else {
            (self.from * (self.to / self.from).powf(t), false)
        }
    }
}
