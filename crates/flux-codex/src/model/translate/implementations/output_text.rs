//! A command's buffered output capped, and the retry counts read from an error message.

pub(in crate::model::translate) fn append_capped(buf: &mut String, chunk: &str, max_bytes: usize) {
    buf.push_str(chunk);
    if buf.len() > max_bytes {
        let drop_to = buf.len() - max_bytes;
        let boundary = (drop_to..=buf.len())
            .find(|&idx| buf.is_char_boundary(idx))
            .unwrap_or(buf.len());
        buf.drain(..boundary);
    }
}

pub(in crate::model::translate) fn parse_retry_counts(text: &str) -> Option<(u32, u32)> {
    for token in text.split_whitespace() {
        if let Some((a, b)) = token.split_once('/')
            && let (Ok(attempt), Ok(max)) = (
                a.trim_matches(|c: char| !c.is_ascii_digit()).parse::<u32>(),
                b.trim_matches(|c: char| !c.is_ascii_digit()).parse::<u32>(),
            )
            && attempt > 0
            && max >= attempt
        {
            return Some((attempt, max));
        }
    }
    None
}
