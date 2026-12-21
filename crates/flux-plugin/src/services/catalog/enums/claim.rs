/// How a published language claims a file, as Flux picks a file's language: by its exact name,
/// then by a pattern of names (the longest wins), then by its extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::services::catalog) enum Claim<'a> {
    Extension,
    Pattern(usize, &'a str),
    FileName,
}
