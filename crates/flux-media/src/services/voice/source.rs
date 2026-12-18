//! An OGG/Opus file's sound: its packets read one at a time (`ogg`) and decoded by libopus to
//! mono at 48 kHz — whatever the stream's channels, Opus decodes to what it is asked.
//!
//! Time is counted in samples at 48 kHz, as Opus's granule positions are: the decoder's first
//! `pre_skip` samples are its warming up, not sound, and the last page's granule position says
//! where the sound ends (the last packet's rest is padding). A seek reads the packets from the
//! start without decoding them (a voice message's packets are a few kilobytes a second) and
//! decodes from 80 ms before the place, as the format asks, so the decoder has settled there.

/// The structs, one per file.
mod structs {
    pub(super) mod info;
    pub(super) mod ogg_opus_source;
}
/// The code: the methods of the types above (one file per type, named as the type's file) and the
/// probing of a file.
mod implementations {
    pub(super) mod file_probe;
    mod info;
    pub(super) mod ogg_opus_source;
}

pub(crate) use implementations::file_probe::probe;
pub(crate) use implementations::ogg_opus_source::RATE;
pub(crate) use structs::info::Info;
pub(crate) use structs::ogg_opus_source::Source;
