use crate::model::settings::ToolZone;

impl ToolZone {
    pub const ALL: [ToolZone; 5] = [
        ToolZone::LeftTop,
        ToolZone::LeftBottom,
        ToolZone::RightTop,
        ToolZone::RightBottom,
        ToolZone::Hidden,
    ];

    /// The zone's key in `panels.tools`.
    pub fn key(self) -> &'static str {
        match self {
            ToolZone::LeftTop => "left_top",
            ToolZone::LeftBottom => "left_bottom",
            ToolZone::RightTop => "right_top",
            ToolZone::RightBottom => "right_bottom",
            ToolZone::Hidden => "hidden",
        }
    }
}
