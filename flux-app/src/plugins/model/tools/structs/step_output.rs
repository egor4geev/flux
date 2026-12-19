use std::rc::Rc;

use crate::base::markdown::Block;

/// How a finished call of a plugin's tool looks in the chat (the plugin's `tool-output`).
#[derive(Clone, Debug, Default)]
pub(crate) struct StepOutput {
    /// The step's line instead of the tool's title.
    pub summary: Option<String>,
    /// Dim on the right of the line.
    pub detail: Option<String>,
    /// The excerpts under the line when the step is open, parsed.
    pub excerpt: Option<Rc<Vec<Block>>>,
}
