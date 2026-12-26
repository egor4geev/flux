/// State of an individual step in the progress strip.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StepState {
    Done,
    Run,
    Bad,
    Stop,
    #[default]
    Next,
}
