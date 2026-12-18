//! A voice message's player: what the app drives, the state its thread and the sound device share.
//!
//! The types apart from the code: `enums/` and `structs/` hold the types, one per file;
//! `implementations/` their methods and trait impls, one file per type, named as the type's file.

/// The enums, one per file.
mod enums {
    pub(super) mod stop;
}
/// The structs, one per file.
mod structs {
    pub(super) mod control;
    pub(super) mod shared;
    pub(super) mod voice_player;
}
/// The methods and trait impls of the types above: one file per type, named as the type's file.
mod implementations {
    mod control;
    mod shared;
    pub(super) mod voice_player;
}

use enums::stop::Stop;
pub use implementations::voice_player::SPEEDS;
use structs::control::Control;
use structs::shared::Shared;
pub use structs::voice_player::VoicePlayer;
