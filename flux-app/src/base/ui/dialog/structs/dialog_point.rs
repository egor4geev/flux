use gpui::SharedString;

use crate::base::icons::IconName;

/// A line with an icon under the message: what a plugin will be able to do (part 8.2).
#[derive(Debug, Clone)]
pub struct DialogPoint {
    pub icon: IconName,
    pub text: SharedString,
    /// Drawn in the warning tone: something to think twice about (a broad permission).
    pub warning: bool,
}
