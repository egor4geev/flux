/// Comment delimiters of a language: single-line prefix (`//`, `#`, `--`) and optional block
/// delimiters (`/*`, `*/` or `<!--`, `-->`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommentSyntax {
    pub line: Option<&'static str>,
    pub block: Option<(&'static str, &'static str)>,
}
