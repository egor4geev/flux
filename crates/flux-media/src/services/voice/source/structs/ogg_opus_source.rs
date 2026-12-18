use std::fs::File;
use std::io::BufReader;

use ogg::reading::PacketReader;
use opus::Decoder;

use crate::services::voice::source::Info;

pub(crate) struct Source {
    pub(in crate::services::voice::source) reader: PacketReader<BufReader<File>>,
    pub(in crate::services::voice::source) decoder: Decoder,
    pub(in crate::services::voice::source) info: Info,
    /// The granule position (a sample at 48 kHz, the pre-skip included) of the next packet's start.
    pub(in crate::services::voice::source) granule: u64,
    /// Decoded samples before this are dropped: the pre-skip, a seek's pre-roll.
    pub(in crate::services::voice::source) keep_from: u64,
    /// The packet a seek stopped at, decoded next.
    pub(in crate::services::voice::source) pending: Option<Vec<u8>>,
    pub(in crate::services::voice::source) buffer: Vec<f32>,
}
