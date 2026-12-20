//! Matching agent programs by executable and arguments.

/// Returns true when `executable` (and lazily `arguments` for Node) matches any of `names`.
pub(in crate::base) fn matches_agent_program(
    executable: &str,
    names: &[String],
    arguments: impl FnOnce() -> String,
) -> bool {
    let file = executable.rsplit(['/', '\\']).next().unwrap_or_default();
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    if names.iter().any(|name| {
        let want = name.rsplit_once('.').map_or(name.as_str(), |(s, _)| s);
        stem.eq_ignore_ascii_case(want)
    }) {
        return true;
    }
    let wants_claude = names.iter().any(|n| n.eq_ignore_ascii_case("claude"));
    wants_claude
        && stem.eq_ignore_ascii_case("node")
        && arguments()
            .replace('\\', "/")
            .contains("@anthropic-ai/claude-code")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_claude_and_agy_processes_independently() {
        let claude = vec!["claude".to_string()];
        let agy = vec!["agy".to_string()];
        let no_arguments = || -> String { panic!("asked for arguments of non-Node program") };

        assert!(matches_agent_program(
            r"C:\Users\me\.local\bin\claude.exe",
            &claude,
            no_arguments
        ));
        assert!(!matches_agent_program(
            r"C:\Users\me\.local\bin\claude.exe",
            &agy,
            no_arguments
        ));
        assert!(matches_agent_program(
            "/Users/me/.local/bin/agy",
            &agy,
            no_arguments
        ));
        assert!(!matches_agent_program(
            "/Users/me/.local/bin/agy",
            &claude,
            no_arguments
        ));
        assert!(!matches_agent_program(
            r"C:\Tools\claude-helper.exe",
            &claude,
            no_arguments
        ));
        let npm = || {
            r#""C:\Program Files\nodejs\node.exe" C:\Users\me\AppData\Roaming\npm\node_modules\@anthropic-ai\claude-code\cli.js"#.to_string()
        };
        assert!(matches_agent_program(
            r"C:\Program Files\nodejs\node.exe",
            &claude,
            npm
        ));
        assert!(!matches_agent_program(
            r"C:\Program Files\nodejs\node.exe",
            &agy,
            || panic!("agy should not inspect node arguments")
        ));
    }
}
