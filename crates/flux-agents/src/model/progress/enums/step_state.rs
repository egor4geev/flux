/// State of an individual step in the progress strip.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StepState {
    Done,
    Run,
    Bad,
    Stop,
    #[default]
    Next,
}
