/// A commit's message: a sentence of the picture (translated), or git's own words.
pub(in crate::welcome::ui::scenes_vcs) enum LogMessage {
    Translated(&'static str),
    Verbatim(&'static str),
}
