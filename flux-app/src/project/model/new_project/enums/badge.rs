use crate::base::icons::IconName;

/// What a preset's badge shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Badge<'a> {
    Icon(IconName),
    /// A few letters: "TS", "Go".
    Letters(&'a str),
}
