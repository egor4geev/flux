use crate::model::content::Rgb;

impl Rgb {
    /// The same color at `factor` brightness (the dim attribute: SGR 2).
    pub fn scaled(self, factor: f32) -> Self {
        let scale = |c: u8| (f32::from(c) * factor).round().clamp(0., 255.) as u8;
        Self::new(scale(self.r), scale(self.g), scale(self.b))
    }
}
