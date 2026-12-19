use std::sync::Arc;

use flux_plugin::api::dialogs::{Form, TextQuestion};

use crate::plugins::api::ToolKey;

/// A plugin's question with a field (a text question, a form of API 0.3), waiting for the overlay
/// window to free up.
pub(crate) enum PendingQuestion {
    Text {
        plugin: Arc<str>,
        id: u64,
        question: TextQuestion,
    },
    Form {
        plugin: Arc<str>,
        id: u64,
        form: Form,
    },
    /// A plugin's dialog window (API 0.5) shown while a dialog or a popup of the user's is open.
    Dialog(ToolKey),
}
