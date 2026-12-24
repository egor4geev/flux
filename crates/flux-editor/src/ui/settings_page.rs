//! Settings → Editor (part 10.5): soft wraps — the files whose long lines wrap, the indent of the
//! wrapped parts, the wrap signs (JetBrains IDEs: Editor → General → Soft Wraps) — how Markdown opens, the
//! question before a terminal closes, the file types plugins are not suggested for. A change applies
//! to the open editors at once; an editor switched with ⌃⌥W keeps its own choice.
//!
//! [`params`] describes them, for the search of Settings too; [`EditorSettingsPage`] draws them.

/// The structs, one per file.
mod structs {
    pub(super) mod editor_settings_page;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod editor_params;
    pub(super) mod editor_settings_page;
    pub(super) mod wrap_example;
}

pub use implementations::editor_params::{init, params};
pub use structs::editor_settings_page::EditorSettingsPage;

use implementations::editor_params::MASKS;
use implementations::wrap_example::wrap_example;
