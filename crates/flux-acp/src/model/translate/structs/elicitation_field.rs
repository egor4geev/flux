/// Metadata kept for one question field in an `elicitation/create` (`mode: "form"`) request.
#[derive(Debug, Clone)]
pub struct ElicitationField {
    pub key: String,
    pub other_key: Option<String>,
    pub title: String,
    pub multi_select: bool,
    /// `(wire_const, display_title)` pairs.
    pub options: Vec<(String, String)>,
}
