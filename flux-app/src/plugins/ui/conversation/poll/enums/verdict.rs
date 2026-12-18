/// How an option of an answered poll is marked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::plugins::ui::conversation::poll) enum Verdict {
    /// Neither chosen nor a quiz's answer: the accent bar, no mark.
    Plain,
    /// The user's choice: ✓ and the accent.
    Chosen,
    /// A quiz's right answer: ✓ in the success color.
    Right,
    /// The user's wrong answer in a quiz: × in the error color.
    Wrong,
}
