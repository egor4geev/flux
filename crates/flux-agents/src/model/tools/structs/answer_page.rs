/// A part of a long text for the model: its end, or what follows a place. The places are counted in
/// bytes from the very beginning, whatever of it is gone.
#[derive(Clone, Copy, Debug, Default)]
pub struct AnswerPage<'a> {
    /// Lines `key: value`: what the text is and how it is doing.
    pub head: &'a str,
    /// What is kept of the text.
    pub text: &'a str,
    /// Bytes gone from its beginning.
    pub gone: usize,
    /// Where to read on from; none — the end is wanted.
    pub offset: Option<usize>,
    /// More may come: the place to read on from is told even at the end.
    pub goes_on: bool,
}
