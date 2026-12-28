/// A single untrusted response. No original headers cross the native boundary.
#[derive(Debug)]
pub struct PreviewResponse {
    pub status: u16,
    pub media_type: String,
    pub bytes: Vec<u8>,
}
