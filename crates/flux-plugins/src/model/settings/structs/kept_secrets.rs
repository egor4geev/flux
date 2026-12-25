use std::collections::HashMap;

use gpui::SharedString;

/// Which secrets of the plugins are kept, by the plugin and the setting's key; never the secrets
/// themselves. Why one couldn't be read or saved stands beside.
#[derive(Default)]
pub(crate) struct KeptSecrets {
    pub(in crate::model::settings) known: HashMap<(String, String), bool>,
    pub(in crate::model::settings) errors: HashMap<(String, String), SharedString>,
}
