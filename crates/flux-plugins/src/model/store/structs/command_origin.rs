use std::path::PathBuf;

use flux_plugin::api::types::CommandSource;

/// Where a plugin's command was run from (part 8.2): the command's context
/// ([`flux_plugin::api::types::CommandContext`]) is made from it when the command runs — the
/// active document and its selections, and these paths.
#[derive(Clone, PartialEq, Debug)]
pub struct CommandOrigin {
    pub source: CommandSource,
    /// The files and folders a menu was opened on: the rows selected in the tree, a tab's file.
    /// Empty — the active document's file.
    pub paths: Vec<PathBuf>,
    /// What a notification's action or a settings button carries (API 0.3): the context's
    /// `argument`.
    pub argument: Option<String>,
}
