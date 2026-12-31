/// What goes on before the program runs.
#[derive(Clone, Debug, PartialEq)]
pub enum StartStep {
    /// The adapter is being installed; the installer's words and the share done.
    Installing { text: String, fraction: Option<f32> },
    /// The program is being built.
    Building,
    /// The adapter starts and takes the breakpoints.
    Connecting,
}
