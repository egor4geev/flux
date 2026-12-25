use gpui::{Entity, FocusHandle, Subscription};

use crate::input::TextInput;

/// The field of a secret being typed; what is kept is never read back.
pub(in crate::ui::params) struct SecretField {
    pub(in crate::ui::params) input: Entity<TextInput>,
    pub(in crate::ui::params) stop: FocusHandle,
    pub(in crate::ui::params) _forward: Subscription,
}
