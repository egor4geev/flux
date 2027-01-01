use std::sync::{Arc, Mutex};

use crate::model::transcript::Record;

/// The plain text of what programs print in a terminal: given to the terminal when it starts
/// ([`TerminalOptions::transcript`]), read by whoever has a copy. Several programs in turn may write
/// to one.
///
/// [`TerminalOptions::transcript`]: crate::TerminalOptions::transcript
#[derive(Clone)]
pub struct Transcript(pub(in crate::model::transcript) Arc<Mutex<Record>>);
