#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SchemaValueKind {
    String,
    Integer,
    Number,
    Boolean,
    Json,
}
