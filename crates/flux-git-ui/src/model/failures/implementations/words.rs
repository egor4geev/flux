/// What git says about its progress, not about the failure.
const PROGRESS: &[&str] = &[
    "Enumerating objects:",
    "Counting objects:",
    "Compressing objects:",
    "Receiving objects:",
    "Unpacking objects:",
    "Writing objects:",
    "Resolving deltas:",
    "Delta compression using",
    "Total ",
];

/// git's output without its progress and its advice on the command line ("hint: …"): a line that was rewritten in place
/// keeps only its last text. Nothing left (git died in the middle of the progress) — the output as it was.
pub(crate) fn without_progress(output: &str) -> String {
    let lines: Vec<&str> = output
        .lines()
        .map(|line| {
            line.rsplit('\r')
                .find(|text| !text.trim().is_empty())
                .unwrap_or_default()
                .trim_end()
        })
        .filter(|line| {
            let said = line.strip_prefix("remote:").unwrap_or(line).trim_start();
            !line.starts_with("hint:")
                && !PROGRESS.iter().any(|progress| said.starts_with(progress))
        })
        .collect();
    let text = lines.join("\n").trim().to_string();
    if text.is_empty() {
        output.trim().to_string()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_goes_and_the_reason_stays() {
        let output = "remote: Enumerating objects: 4, done.        \nremote: Counting objects:  25% (1/4)\rremote: Counting objects: 100% (4/4), done.\nremote: Total 3 (delta 1), reused 0 (delta 0)\nFrom /tmp/remote\n   1a2b3c4..5d6e7f8  main -> origin/main\nhint: Diverging branches can't be fast-forwarded, you need to either:\nhint:\nfatal: Not possible to fast-forward, aborting.\n";
        assert_eq!(
            without_progress(output),
            "From /tmp/remote\n   1a2b3c4..5d6e7f8  main -> origin/main\nfatal: Not possible to fast-forward, aborting."
        );
    }

    #[test]
    fn the_servers_own_words_stay() {
        let output = "remote: Repository not found.\nfatal: repository 'x' not found";
        assert_eq!(without_progress(output), output);
    }

    #[test]
    fn progress_alone_is_better_than_nothing() {
        assert_eq!(
            without_progress("Receiving objects:  10% (1/10)\n"),
            "Receiving objects:  10% (1/10)"
        );
    }
}
