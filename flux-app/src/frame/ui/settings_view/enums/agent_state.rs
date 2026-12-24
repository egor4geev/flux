use std::time::SystemTime;

/// How an agent is now, in one word: its page tells it with a dot, and what to do about it with a card.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::frame::ui::settings_view) enum AgentState {
    /// Its program is being looked for or asked.
    Checking,
    /// Its program isn't on this computer.
    Missing,
    /// Windows: its program needs Git for Windows.
    NeedsGit,
    SignedOut,
    /// Its program is there and doesn't answer: why, in its own words.
    Down(String),
    /// Stopped: the IP address is in a country of its list.
    Blocked,
    /// Stopped: the country couldn't be found out — the network is most likely gone.
    Offline,
    /// The subscription's limit is used up, until then.
    Spent(SystemTime),
    Ready,
}
