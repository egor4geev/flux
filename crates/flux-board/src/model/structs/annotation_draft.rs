/// Pending pin placed by the user in annotation mode before clicking Add or Cancel.
#[derive(Clone, Debug, PartialEq)]
pub struct AnnotationDraft {
    pub board_id: String,
    pub board_title: String,
    /// Horizontal position in `[0.0, 1.0]` relative to the displayed snapshot rectangle.
    pub x: f32,
    /// Vertical position in `[0.0, 1.0]` relative to the displayed snapshot rectangle.
    pub y: f32,
}
