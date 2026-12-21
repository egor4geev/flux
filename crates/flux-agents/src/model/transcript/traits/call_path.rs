use std::path::Path;

/// The file a tool call is about.
pub(crate) trait CallPath {
    fn call_path(&self) -> Option<&Path>;
}
