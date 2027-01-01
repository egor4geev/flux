use alacritty_terminal::vte::Parser;
use futures::channel::mpsc::Sender;

use crate::model::transcript::PlainText;

/// What is behind a [`Transcript`](crate::Transcript).
#[derive(Default)]
pub(in crate::model::transcript) struct Record {
    /// An escape sequence may come in two reads.
    pub(in crate::model::transcript) parser: Parser,
    pub(in crate::model::transcript) text: PlainText,
    /// Who waits for more.
    pub(in crate::model::transcript) listeners: Vec<Sender<()>>,
}
