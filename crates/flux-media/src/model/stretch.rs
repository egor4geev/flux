//! Faster speech at the same pitch: WSOLA (waveform-similarity overlap-add). The input is cut into
//! frames of 20 ms overlapping by half, taken `speed` times further apart than they are put down;
//! each frame moves (within ±7.5 ms) to where its start looks most like the continuation of the
//! previous frame, so the joins fall in step with the voice's periods and neither click nor echo.
//! At 1× the frames are taken where they are put down: the sound comes out as it went in.

/// The structs, one per file.
mod structs {
    pub(super) mod piece;
    pub(super) mod time_stretch;
}
/// The methods of the stretch, with its constants.
mod implementations {
    pub(super) mod time_stretch;
}

pub(crate) use structs::piece::Piece;
pub(crate) use structs::time_stretch::Stretch;
