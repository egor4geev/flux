use flux_agent::TerminalCommand;

/// A path for a shell command line: as it is when it has nothing special, else in single quotes.
pub fn shell_quote(text: &str) -> String {
    let plain = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+=:@%,".contains(c));
    if plain {
        text.to_string()
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

/// Formats a [`TerminalCommand`] for the terminal's shell.
pub fn format_terminal_command(cmd: &TerminalCommand) -> String {
    let program = cmd.program.to_string_lossy();
    let args: Vec<&str> = cmd.args.iter().map(String::as_str).collect();
    terminal_command(&program, &args)
}

/// A command line for the terminal's shell that runs `program` with `args`: POSIX quoting for the
/// shells of macOS; on Windows PowerShell's, the terminal's shell there.
pub fn terminal_command(program: &str, args: &[&str]) -> String {
    terminal_command_for(program, args, cfg!(windows))
}

/// [`terminal_command`] for PowerShell (`powershell`) or a POSIX shell. PowerShell runs a quoted
/// path only after its call operator: `& 'C:\My Tools\claude.exe' auth login`.
fn terminal_command_for(program: &str, args: &[&str], powershell: bool) -> String {
    let quote = |text: &str| match powershell {
        true => powershell_quote(text),
        false => shell_quote(text),
    };
    let mut line = match powershell {
        true => format!("& {}", quote(program)),
        false => quote(program),
    };
    for arg in args {
        line.push(' ');
        line.push_str(&quote(arg));
    }
    line
}

/// A word for PowerShell: as it is when it has nothing special, else in single quotes (a quote
/// inside doubled).
fn powershell_quote(text: &str) -> String {
    let plain = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/\\._-:".contains(c));
    if plain {
        text.to_string()
    } else {
        format!("'{}'", text.replace('\'', "''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn powershell_command_lines() {
        assert_eq!(
            terminal_command_for(
                r"C:\Users\me\.local\bin\claude.exe",
                &["auth", "login"],
                true
            ),
            r"& C:\Users\me\.local\bin\claude.exe auth login"
        );
        assert_eq!(
            terminal_command_for(r"C:\My Tools\claude.cmd", &["--resume", "a1"], true),
            r"& 'C:\My Tools\claude.cmd' --resume a1"
        );
        assert_eq!(powershell_quote("it's"), "'it''s'");
        // macOS keeps its POSIX quoting.
        assert_eq!(
            terminal_command_for("/Users/me/My Tools/claude", &["auth", "login"], false),
            "'/Users/me/My Tools/claude' auth login"
        );
    }

    #[test]
    fn shell_quoting() {
        assert_eq!(
            shell_quote("/opt/homebrew/bin/claude"),
            "/opt/homebrew/bin/claude"
        );
        assert_eq!(
            shell_quote("/Users/me/My Tools/claude"),
            "'/Users/me/My Tools/claude'"
        );
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
        let call = if cfg!(windows) { "& " } else { "" };
        assert_eq!(
            format_terminal_command(&TerminalCommand {
                program: PathBuf::from("/opt/homebrew/bin/claude"),
                args: vec!["--resume".into(), "3615c7de-b3bc".into()],
                env: Vec::new(),
            }),
            format!("{call}/opt/homebrew/bin/claude --resume 3615c7de-b3bc")
        );
        assert_eq!(
            format_terminal_command(&TerminalCommand {
                program: PathBuf::from("/opt/homebrew/bin/claude"),
                args: Vec::new(),
                env: Vec::new(),
            }),
            format!("{call}/opt/homebrew/bin/claude")
        );
    }
}
