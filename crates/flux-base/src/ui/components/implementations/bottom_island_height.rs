use crate::ui::components::BottomIslandHeight;

impl BottomIslandHeight {
    pub const DEFAULT: f32 = 300.;
    pub const MIN: f32 = 120.;
    /// The island takes at most this share of the window's height.
    pub const MAX_SHARE: f32 = 0.7;
    /// The title bar, the tabs, the status bar and a few lines of code.
    const CODE: f32 = 200.;

    pub fn new() -> Self {
        Self(std::rc::Rc::new(std::cell::Cell::new(Self::DEFAULT)))
    }

    /// The most for an island that is read together with the code over it, in a window `height`
    /// high: some of the code stays in sight in a low window, and in one with large letters.
    pub fn most_beside_code(height: f32) -> f32 {
        (height * Self::MAX_SHARE).min(height - Self::CODE)
    }

    /// The height, within the limits for a window allowing `max` (it may have shrunk).
    pub fn get_within(&self, max: f32) -> f32 {
        self.0.get().min(max).max(Self::MIN)
    }

    /// Sets the height, kept within the limits.
    pub fn set_within(&self, height: f32, max: f32) {
        self.0.set(height.clamp(Self::MIN, max.max(Self::MIN)));
    }
}

impl Default for BottomIslandHeight {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_stays_in_sight_over_the_debugger() {
        let height = BottomIslandHeight::new();
        let within = |window: f32| {
            let most = BottomIslandHeight::most_beside_code(window);
            height.get_within(most)
        };
        // A common window; the same one with letters twice as large; a small one with them.
        assert_eq!(within(821.), BottomIslandHeight::DEFAULT);
        assert_eq!(within(410.), 210.);
        assert_eq!(within(310.), BottomIslandHeight::MIN);
    }
}
