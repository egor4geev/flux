/// Where the buttons of the tools stand (`panels.tools`): the ids the user placed, zone by zone, in
/// their order. A tool that is in no list stands where it does by default, after those placed; an id
/// whose tool isn't there now (a plugin turned off) keeps its place.
///
/// The ids are stable and never translated: [`TOOLS`](crate::model::settings::TOOLS) for Flux's own,
/// `plugin:<plugin>/<window>` for the plugins' windows
/// ([`plugin_tool_id`](crate::model::settings::plugin_tool_id)).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolLayout {
    pub left_top: Vec<String>,
    pub left_bottom: Vec<String>,
    pub right_top: Vec<String>,
    pub right_bottom: Vec<String>,
    pub hidden: Vec<String>,
}
