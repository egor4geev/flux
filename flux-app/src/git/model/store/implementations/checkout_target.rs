use crate::git::model::store::CheckoutTarget;

impl CheckoutTarget {
    /// The name the user picked, for messages.
    pub fn name(&self) -> &str {
        match self {
            CheckoutTarget::Local(name) | CheckoutTarget::Revision(name) => name,
            CheckoutTarget::Remote { remote_branch, .. } => remote_branch,
        }
    }
}
