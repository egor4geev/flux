//! Mouse gestures and keyboard actions for selecting conversation text.
mod implementations {
    pub(super) mod mouse_selection;
    pub(super) mod selection_keys;
}
pub(crate) use flux_base::selection::{Collect, Joint, prune};
pub(crate) use implementations::mouse_selection::{drag_listener, mouse_down};
pub(crate) use implementations::selection_keys::{actions, init};
