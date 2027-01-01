/// A place as the output writes it: `src/a.js:3:7`.
pub(in crate::model::parsing) struct NamedPlace {
    /// Where it begins in the text, where its path ends and where all of it does.
    pub(in crate::model::parsing) start: usize,
    pub(in crate::model::parsing) path_end: usize,
    pub(in crate::model::parsing) end: usize,
    pub(in crate::model::parsing) file: String,
    pub(in crate::model::parsing) line: u32,
    pub(in crate::model::parsing) column: Option<u32>,
}
