//! The two transactions for redoing and undoing an edit.

use crate::Transaction;

#[derive(Debug, Clone)]
pub struct Revision {
    /// An edit together with the selection after it.
    pub transaction: Transaction,
    /// The inverse edit together with the selection before it.
    pub inversion: Transaction,
}
