/// Events emitted by the Run target selector popover.
#[derive(Clone, Debug)]
pub(crate) enum RunPopoverEvent {
    Select(String),
    QuickRun(String),
    Edit(String),
    OpenModal,
}
