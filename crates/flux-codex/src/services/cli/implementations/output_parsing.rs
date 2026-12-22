//! The CLI's output read: the version and the first line of a message.

/// Extracts the version token from `codex --version` output.
pub fn parse_version_output(text: &str) -> Option<String> {
    let line = first_non_empty_line(text)?;
    let version = line
        .split_whitespace()
        .find(|tok| {
            let trimmed = tok.strip_prefix('v').unwrap_or(tok);
            trimmed.chars().next().is_some_and(|ch| ch.is_ascii_digit())
        })
        .map(|tok| tok.strip_prefix('v').unwrap_or(tok))
        .unwrap_or(line);
    Some(version.to_string())
}

pub(in crate::services::cli) fn first_non_empty_line(text: &str) -> Option<&str> {
    text.lines().map(str::trim).find(|line| !line.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_codex_version_strings() {
        assert_eq!(
            parse_version_output("codex-cli 0.178.0\n"),
            Some("0.178.0".into())
        );
        assert_eq!(parse_version_output("v0.177.4"), Some("0.177.4".into()));
        assert_eq!(
            parse_version_output("   \n0.178.0\n"),
            Some("0.178.0".into())
        );
        assert_eq!(parse_version_output("   \n"), None);
    }
}
