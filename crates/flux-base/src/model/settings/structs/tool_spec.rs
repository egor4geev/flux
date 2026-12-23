use crate::model::settings::ToolZone;

/// One of Flux's own tools, for the strips: its stable id and where it stands by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolSpec {
    pub id: &'static str,
    pub zone: ToolZone,
}
