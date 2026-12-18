//! Who authored the content carried by a trigger event.

/// Who authored the content carried by a trigger event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerSource {
    Author,
    OtherPerson,
    System,
}
