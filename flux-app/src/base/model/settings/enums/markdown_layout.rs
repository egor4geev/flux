/// How a Markdown file opens (part 10.4), as the three buttons of JetBrains IDEs' Markdown editor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MarkdownLayout {
    /// The text only.
    Editor,
    /// The text and its preview side by side.
    #[default]
    Split,
    /// The preview only.
    Preview,
}
