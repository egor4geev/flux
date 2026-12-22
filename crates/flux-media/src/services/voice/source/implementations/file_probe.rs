//! What a file holds before it plays: its channels, its pre-skip, its length to the last
//! granule.

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use ogg::reading::PacketReader;

use crate::MediaError;
use crate::services::voice::source::Info;

/// Reads the headers and the last page's granule position.
pub(crate) fn probe(path: &Path) -> Result<Info, MediaError> {
    let mut file = File::open(path)?;
    let mut reader = PacketReader::new(BufReader::new(&mut file));
    let head = reader
        .read_packet()
        .map_err(|error| MediaError::Format(format!("OGG: {error}")))?
        .ok_or_else(|| MediaError::Format("an empty file".into()))?;
    let data = &head.data;
    if data.len() < 19 || &data[..8] != b"OpusHead" || data[8] & 0xf0 != 0 {
        return Err(MediaError::Format("not OGG/Opus".into()));
    }
    let serial = head.stream_serial();
    let pre_skip = u64::from(u16::from_le_bytes([data[10], data[11]]));
    let gain = i16::from_le_bytes([data[16], data[17]]);
    drop(reader);
    let end = last_granule(&mut file, serial)?;
    Ok(Info {
        serial,
        pre_skip,
        gain,
        end,
    })
}

/// The granule position of the stream's last page: found from the file's end.
fn last_granule(file: &mut File, serial: u32) -> Result<u64, MediaError> {
    let length = file.metadata()?.len();
    let mut tail = 64 * 1024;
    loop {
        let start = length.saturating_sub(tail);
        file.seek(SeekFrom::Start(start))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        // A page's header: "OggS", version 0, flags, the granule position, the serial.
        let found = (0..bytes.len().saturating_sub(27)).rev().find_map(|at| {
            let header = &bytes[at..at + 27];
            let granule = u64::from_le_bytes(header[6..14].try_into().unwrap());
            (&header[..4] == b"OggS"
                && header[4] == 0
                && u32::from_le_bytes(header[14..18].try_into().unwrap()) == serial
                && granule != u64::MAX)
                .then_some(granule)
        });
        match found {
            Some(granule) => return Ok(granule),
            None if start == 0 => return Err(MediaError::Format("OGG: no audio pages".into())),
            None => tail *= 4,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_opus() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny.mp4");
        assert!(matches!(probe(&path), Err(MediaError::Format(_))));
    }
}
