use serde::{Deserialize, Serialize};

/// Position of a node or zone on the visual canvas (logical points).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct LayoutPoint {
    pub x: f32,
    pub y: f32,
}
