//! What is asked before terminals with running commands close.

use flux_base::i18n::{tr, trf};
use flux_base::tab_strip::shorten;

/// A command line in the title of the question is no longer than this.
const COMMAND_MAX_CHARS: usize = 44;

/// The title and the sentence of the question about the `commands` that run in what closes.
pub(crate) fn question(commands: &[String]) -> (String, String) {
    let mut names: Vec<String> = Vec::new();
    for command in commands {
        let name = shorten(command, COMMAND_MAX_CHARS);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    match names.as_slice() {
        [name] if commands.len() == 1 => (
            trf("Terminate “{0}”?", &[name]),
            tr("The process is still running in this terminal.").to_string(),
        ),
        names => (
            tr("Terminate running processes?").to_string(),
            trf("Still running: {0}.", &[&names.join(", ")]),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(commands: &[&str]) -> (String, String) {
        let commands: Vec<String> = commands.iter().map(|command| command.to_string()).collect();
        question(&commands)
    }

    #[test]
    fn one_command_is_named_in_the_title() {
        let (title, text) = asked(&["cargo run"]);
        assert_eq!(title, "Terminate “cargo run”?");
        assert_eq!(text, "The process is still running in this terminal.");
        let (title, _) = asked(&[&"x".repeat(200)]);
        assert!(title.chars().count() < 70, "{title}");
    }

    #[test]
    fn several_commands_are_one_sentence() {
        let (title, text) = asked(&["cargo run", "sleep 100", "cargo run"]);
        assert_eq!(title, "Terminate running processes?");
        assert_eq!(text, "Still running: cargo run, sleep 100.");
        // The same command twice is still two processes.
        assert_eq!(asked(&["top", "top"]).1, "Still running: top.");
    }
}
