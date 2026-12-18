/// An HTML tag at `start` (`<kbd>`, `</b>`, `<img src=… alt=…>`): its name (lowercase), whether it
/// closes, its attributes, where it ends.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Tag {
    pub name: String,
    pub closing: bool,
    pub attributes: Vec<(String, String)>,
    pub end: usize,
}
