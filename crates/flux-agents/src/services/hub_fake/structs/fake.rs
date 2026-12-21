use flux_plugin::claude_remote::{AwakeMode, RemoteSession};

/// The made-up world.
pub(in crate::services::hub_fake) struct Fake {
    pub(in crate::services::hub_fake) sessions: Vec<RemoteSession>,
    /// The first watch started the story.
    pub(in crate::services::hub_fake) told: bool,
    pub(in crate::services::hub_fake) awake: AwakeMode,
    /// The session ids given so far.
    pub(in crate::services::hub_fake) next: u32,
}
