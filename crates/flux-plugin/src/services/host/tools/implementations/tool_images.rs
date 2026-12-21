//! Which images a tool may return.

pub(in crate::services::host::tools) fn valid_image_mime(mime: &str) -> bool {
    matches!(
        mime,
        "image/jpeg" | "image/png" | "image/webp" | "image/gif"
    )
}
