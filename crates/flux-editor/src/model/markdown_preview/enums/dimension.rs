#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Dimension {
    Pixels(f32),
    Percent(f32),
}
