use std::path::PathBuf;

/// `file:///Users/me/x` → `/Users/me/x` (percent-escapes decoded).
pub(crate) fn file_path(rest: &str) -> PathBuf {
    let path = rest.strip_prefix("localhost").unwrap_or(rest);
    PathBuf::from(percent_decode(path))
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(byte) = u8::from_str_radix(&text[i + 1..i + 3], 16)
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_urls() {
        assert_eq!(
            file_path("/Users/me/My%20Folder/x.zip"),
            PathBuf::from("/Users/me/My Folder/x.zip")
        );
        assert_eq!(file_path("localhost/tmp/a"), PathBuf::from("/tmp/a"));
    }
}
