/// What a span of the field's Markdown makes of its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bold,
    Italic,
    Strikethrough,
    Spoiler,
    Code,
    Link,
}
