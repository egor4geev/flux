use gpui::IntoElement;

use crate::params::Param;

/// The control of a parameter alone, where the page tells its name itself (the steps of the first
/// run).
#[derive(IntoElement)]
pub struct ParamControl {
    pub(in crate::ui::params) param: Param,
}
