use crate::api::{LiveRunAction, LiveRunId};
use crate::model::console::LiveLook;

/// A strip under a session in the console: what its agent runs in the window, in words.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LiveStrip {
    pub(crate) id: LiveRunId,
    pub(crate) look: LiveLook,
    /// The configuration, or the test.
    pub(crate) title: String,
    pub(crate) words: String,
    /// The same for a narrow console.
    pub(crate) short: String,
    /// The end of both that is never cut: the line of "parser.rs:142".
    pub(crate) tail: String,
    /// "2 failed".
    pub(crate) failed: Option<String>,
    /// How much of it is done, when that is known.
    pub(crate) share: Option<f32>,
    /// It gets somewhere by itself: its sign beats.
    pub(crate) going: bool,
    pub(crate) actions: Vec<LiveRunAction>,
}
