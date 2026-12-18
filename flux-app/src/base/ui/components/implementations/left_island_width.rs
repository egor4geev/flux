use crate::base::ui::components::LeftIslandWidth;

impl LeftIslandWidth {
    pub const DEFAULT: f32 = 260.;
    /// The commit window's buttons («Commit», «Commit and Push…») need this much.
    pub const MIN: f32 = 220.;
    pub const MAX: f32 = 640.;

    pub fn new() -> Self {
        Self(std::rc::Rc::new(std::cell::Cell::new(Self::DEFAULT)))
    }

    pub fn get(&self) -> f32 {
        self.0.get()
    }

    /// Sets the width, kept within the limits.
    pub fn set(&self, width: f32) {
        self.0.set(width.clamp(Self::MIN, Self::MAX));
    }
}

impl Default for LeftIslandWidth {
    fn default() -> Self {
        Self::new()
    }
}
