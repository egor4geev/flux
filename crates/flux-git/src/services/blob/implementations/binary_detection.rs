/// How many leading bytes are checked for NUL to call content binary (as git does).
const BINARY_PROBE: usize = 8000;

/// Whether content is binary: a NUL byte among the first 8000 bytes, as git decides.
pub fn is_binary(content: &[u8]) -> bool {
    content[..content.len().min(BINARY_PROBE)].contains(&0)
}
