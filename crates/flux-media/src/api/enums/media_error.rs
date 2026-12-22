/// Why a file can't be played.
#[derive(Debug)]
pub enum MediaError {
    /// The file can't be read.
    Io(std::io::Error),
    /// The file isn't what it should be: not OGG/Opus, a broken FXA, a video without a track.
    Format(String),
    /// The sound device: none, or it failed.
    Device(String),
    /// This system can't play it: a Windows without Media Foundation (an N edition without its
    /// media features, a server), a platform without a video backend. A format without a decoder
    /// here (HEVC on a Windows without the system's extension) is found once the file is read: a
    /// video's `error`.
    Unsupported(String),
}
