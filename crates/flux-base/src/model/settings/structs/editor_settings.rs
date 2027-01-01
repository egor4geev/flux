/// Settings → Editor (part 10.5), as JetBrains IDEs' Editor → General → Soft Wraps.
#[derive(Debug, Clone, PartialEq)]
pub struct EditorSettings {
    /// Files whose long lines wrap by default: masks of their names (`*.md`); the editor's own
    /// switch (⌃⌥W) overrides it for one editor.
    pub soft_wrap_files: Vec<String>,
    /// A wrapped part of a line starts at the line's indent ("Use original line's indent for wrapped
    /// parts").
    pub soft_wrap_indent: bool,
    /// Spaces added to that indent ("Add additional indent").
    pub soft_wrap_extra_indent: u32,
    /// The soft-wrap signs show on the caret's line only ("Only show soft-wrap indicators for the
    /// current line"); otherwise on every wrapped line.
    pub soft_wrap_signs_current_line_only: bool,
    /// Inserts the matching bracket or quote while typing, wraps selections, and deletes empty
    /// pairs on Backspace.
    pub close_brackets_and_quotes: bool,
    /// While a program being debugged stands, the code shows what its variables hold.
    pub debug_values: bool,
}
