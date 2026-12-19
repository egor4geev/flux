/// Install progress for the status bar: "Downloading Node.js", 0.4.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub text: String,
    pub fraction: Option<f32>,
}
