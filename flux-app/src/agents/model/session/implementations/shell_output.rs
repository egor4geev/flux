use flux_agent::shell;

/// Maximum bytes kept per `!` command stream for the agent before middle-truncating.
const SHELL_KEEP: usize = 1 << 20;

pub(in crate::agents::model::session) fn keep(kept: &mut String, text: &str) {
    shell::append(kept, text);
    if kept.len() > SHELL_KEEP {
        *kept = shell::cut(kept, SHELL_KEEP / 2);
    }
}
