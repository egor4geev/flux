//! Whether an agent may go now, by the country check (`base::region_guard`).

use crate::region_guard::Refusal;

/// Whether an agent may go now ([`gate_for`]).
///
/// [`gate_for`]: crate::region_guard::gate_for
#[derive(Debug, Clone, PartialEq)]
pub enum Gate {
    Go,
    /// An answer is on its way: wait for it ([`wait_for`]).
    ///
    /// [`wait_for`]: crate::region_guard::wait_for
    Wait,
    Refuse(Refusal),
}
