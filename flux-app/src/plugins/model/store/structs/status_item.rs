use gpui::SharedString;

use crate::plugins::actions::RunCommand;

/// A plugin's status bar item, as the plugin last set it.
pub struct StatusItem {
    pub plugin: SharedString,
    pub id: SharedString,
    pub text: SharedString,
    pub tooltip: Option<SharedString>,
    pub command: Option<RunCommand>,
}
