/// One of the status bar's own items: its stable id and whether a new profile shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusItem {
    pub id: &'static str,
    pub shown: bool,
}
