use serde::{Deserialize, Serialize};

use crate::api::ZoneTone;

/// Semantic visual zone (backdrop frame on the canvas).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub id: String,
    pub title: String,
    pub tone: ZoneTone,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
