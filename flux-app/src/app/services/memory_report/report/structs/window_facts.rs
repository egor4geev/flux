use gpui::GraphicsMemory;

/// A window: its size in points, its scale, and what its renderer holds in the GPU's memory.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WindowFacts {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    /// `None` where gpui can't tell (Linux).
    pub graphics: Option<GraphicsMemory>,
}
