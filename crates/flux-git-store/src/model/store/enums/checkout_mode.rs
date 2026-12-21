/// What to do with local changes that are in the way of a checkout (JetBrains' question).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckoutMode {
    /// Plain checkout: changes that don't conflict come along, others make it fail.
    Normal,
    /// Smart Checkout: stash, checkout, unstash.
    Smart,
    /// Force Checkout: the local changes in the way are lost.
    Force,
}
