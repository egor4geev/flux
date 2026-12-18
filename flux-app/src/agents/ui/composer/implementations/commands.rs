/// Paths for a `!` command, separated by spaces: quoted (single quotes, as Git Bash on Windows
/// takes them too) when they hold anything a shell would split or expand — Windows' backslashes
/// among them.
pub(in crate::agents::ui::composer) fn shell_words(paths: &[std::path::PathBuf]) -> String {
    paths
        .iter()
        .map(|path| {
            let path = path.to_string_lossy();
            let plain = path.chars().all(|ch| {
                ch.is_alphanumeric() || matches!(ch, '/' | '.' | '-' | '_' | ':' | '+' | ',' | '@')
            });
            if plain {
                path.into_owned()
            } else {
                format!("'{}'", path.replace('\'', "'\\''"))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// "28.9k".
pub(in crate::agents::ui::composer) fn short_tokens(tokens: u64) -> String {
    match tokens {
        0..1_000 => tokens.to_string(),
        1_000..1_000_000 => {
            let thousands = tokens as f64 / 1000.;
            if thousands < 100. {
                format!("{thousands:.1}k").replace(".0k", "k")
            } else {
                format!("{thousands:.0}k")
            }
        }
        _ => format!("{:.1}M", tokens as f64 / 1_000_000.).replace(".0M", "M"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn pasted_files_become_shell_words() {
        let paths = |list: &[&str]| list.iter().map(PathBuf::from).collect::<Vec<_>>();
        assert_eq!(
            shell_words(&paths(&["/p/src/main.rs", "/p/My Docs/it's.txt"])),
            "/p/src/main.rs '/p/My Docs/it'\\''s.txt'"
        );
        assert_eq!(
            shell_words(&paths(&[r"C:\Users\me\a.txt"])),
            r"'C:\Users\me\a.txt'"
        );
    }

    #[test]
    fn token_counts_are_short() {
        assert_eq!(short_tokens(950), "950");
        assert_eq!(short_tokens(28_900), "28.9k");
        assert_eq!(short_tokens(200_000), "200k");
        assert_eq!(short_tokens(1_000_000), "1M");
    }
}
