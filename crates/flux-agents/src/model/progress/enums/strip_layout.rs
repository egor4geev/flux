/// Responsive width tier of the progress strip (mirrors the prototype's container breakpoints).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StripLayout {
    /// Over 600 px: inline answer buttons, step dashes, title and side note.
    #[default]
    Wide,
    /// 471–600 px: hides redundant title, folds question answers behind the "Reply" button.
    Medium,
    /// Up to 470 px: compact step dashes, hides side counter, folds question answers behind "Reply".
    Compact,
}
