/// One user-authored note anchored to a normalized point `(x, y)` in `[0.0, 1.0]` of a board's
/// rendered content rectangle. Never constructed from untrusted page messages.
#[derive(Clone, Debug, PartialEq)]
pub struct BoardAnnotation {
    pub id: u64,
    /// Untrusted JSON from an inspection of this point. Never an executable action.
    pub element: Option<String>,
    /// A native capture, shared by notes made on the same frame.
    pub screenshot: Option<std::sync::Arc<[u8]>>,
    pub board_id: String,
    pub board_title: String,
    /// Horizontal position in `[0.0, 1.0]` relative to the displayed snapshot rectangle.
    pub x: f32,
    /// Vertical position in `[0.0, 1.0]` relative to the displayed snapshot rectangle.
    pub y: f32,
    /// Sanitized user note text.
    pub text: String,
}
