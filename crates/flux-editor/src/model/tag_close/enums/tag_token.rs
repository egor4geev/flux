/// Lightweight tag token emitted while balancing opening and closing tags in a window.
pub(in crate::model::tag_close) enum TagToken {
    Open { name: String, lt: usize },
    Close { name: String },
}
