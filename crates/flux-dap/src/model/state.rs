pub use structs::console::Console;
pub use structs::console_line::ConsoleLine;
pub use structs::debug_state::DebugState;
use structs::tree::Tree;
pub use structs::variable_path::VariablePath;
pub use structs::variable_row::VariableRow;
pub use structs::watch::Watch;
mod structs {
    pub(super) mod console;
    pub(super) mod console_line;
    pub(super) mod debug_state;
    pub(super) mod tree;
    pub(super) mod variable_path;
    pub(super) mod variable_row;
    pub(super) mod watch;
}
mod implementations {
    pub(super) mod console;
    pub(super) mod debug_state;
    #[cfg(test)]
    mod tests;
    pub(super) mod tree;
}
