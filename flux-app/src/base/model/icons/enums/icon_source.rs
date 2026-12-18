use gpui::SharedString;

use crate::base::model::icons::IconName;

/// What an icon is drawn from: one of Flux's own, or an SVG of a plugin (an asset path,
/// [`plugin_asset`](crate::base::model::icons::implementations::plugin_assets::plugin_asset)).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum IconSource {
    Builtin(IconName),
    Asset(SharedString),
}
