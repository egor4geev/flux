/// A call ended by Flux or the user, not by the plugin's answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CallEnd {
    /// Esc, the stop button: the plugin hears `tool-cancelled`, Claude gets an error.
    Interrupted,
    /// The CLI withdrew the call or its process ended (the session closed): the plugin hears
    /// `tool-cancelled`; nobody waits for an answer.
    Withdrawn,
    /// The plugin stopped: Claude gets an error; the instance is gone.
    PluginStopped,
}
