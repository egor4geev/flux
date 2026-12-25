use flux_base::icons::IconName;

use crate::status::Tone;

/// The second line of a session's row: what happens in it, under its own sign.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RowState {
    pub(crate) icon: IconName,
    pub(crate) text: String,
    pub(crate) tone: Tone,
}
