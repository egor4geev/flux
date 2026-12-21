/// What a pattern's `#set!` says.
#[derive(Default)]
pub(in crate::model::injection) struct PatternSettings {
    pub(in crate::model::injection) language: Option<String>,
    pub(in crate::model::injection) combined: bool,
    pub(in crate::model::injection) include_children: bool,
}
