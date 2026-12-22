//! Settings → Editor (part 10.5): soft wraps — the files whose long lines wrap, the indent of the
//! wrapped parts, the wrap signs (JetBrains IDEs: Editor → General → Soft Wraps). A change applies
//! to the open editors at once; an editor switched with ⌃⌥W keeps its own choice.

/// The structs, one per file.
mod structs {
    pub(super) mod editor_settings_page;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod editor_settings_page;
    pub(super) mod page_setup;
}

pub use implementations::page_setup::init;
pub use structs::editor_settings_page::EditorSettingsPage;

use implementations::page_setup::{EXTRA_INDENTS, change, switch_row};
