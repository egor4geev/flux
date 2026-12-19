use crate::base::ui::components::RightIslandWidth;

impl RightIslandWidth {
    pub const DEFAULT: f32 = 340.;
    pub const MIN: f32 = 260.;
    pub const MAX: f32 = 720.;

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

impl Default for RightIslandWidth {
    fn default() -> Self {
        Self::new()
    }
}
