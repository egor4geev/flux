//! What a file that is run is made of. Only its bytes are read.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use crate::model::launching::program_name;
use crate::services::preparing::Binary;

/// Larger ones aren't searched: they are taken for what they most likely are.
const LARGEST: u64 = 1 << 30;

pub(in crate::services::preparing) fn of(path: &Path) -> Option<Binary> {
    let head = head(path);
    if let Some(line) = head.strip_prefix(b"#!") {
        return Some(Binary::Script(interpreter(line)));
    }
    let known = is_mach(&head) || head.starts_with(b"\x7fELF") || head.starts_with(b"MZ");
    if !known {
        return None;
    }
    let size = fs::metadata(path).map_or(0, |about| about.len());
    let bytes = match size <= LARGEST {
        true => fs::read(path).ok()?,
        false => return Some(Binary::Native { lines: true }),
    };
    if is_go(&bytes) {
        return Some(Binary::Go);
    }
    let beside = |end: &str| {
        let mut name = path.as_os_str().to_owned();
        name.push(end);
        Path::new(&name).exists()
    };
    let lines = match is_mach(&bytes) {
        true => beside(".dSYM") || mach_lines(&bytes).unwrap_or(true),
        // MinGW names its sections as Linux does.
        false => {
            path.with_extension("pdb").is_file()
                || [&b".debug_info"[..], b".gnu_debuglink", b".zdebug_info"]
                    .iter()
                    .any(|name| find(&bytes, name).is_some())
        }
    };
    Some(Binary::Native { lines })
}

/// Whether a program was built from `folder` as it is written: its lines are in files of this path.
pub(in crate::services::preparing) fn is_from(program: &Path, folder: &Path) -> bool {
    let small = fs::metadata(program).is_ok_and(|about| about.len() <= LARGEST);
    let bytes = small.then(|| fs::read(program).unwrap_or_default());
    // A text of its own, not the end of a longer path.
    let mut text = vec![0];
    text.extend(folder.to_string_lossy().bytes());
    bytes.is_some_and(|bytes| find(&bytes, &text).is_some())
}

/// The beginning of a file, as much as its first lines take.
pub(in crate::services::preparing) fn head(path: &Path) -> Vec<u8> {
    let mut head = Vec::new();
    if let Ok(file) = File::open(path) {
        let _ = file.take(4096).read_to_end(&mut head);
    }
    head
}

/// `python3` of `#!/usr/bin/env -S python3 -u`.
fn interpreter(line: &[u8]) -> String {
    let line = line.split(|byte| *byte == b'\n').next().unwrap_or_default();
    let line = String::from_utf8_lossy(line);
    let mut words = line.split_whitespace().map(program_name);
    let named = words.find(|word| *word != "env" && !word.starts_with('-') && !word.contains('='));
    named.unwrap_or_default().to_string()
}

/// 64 bits, the bytes in this machine's order; or several systems' programs in one file.
fn is_mach(bytes: &[u8]) -> bool {
    [[0xcf, 0xfa, 0xed, 0xfe], [0xca, 0xfe, 0xba, 0xbe]]
        .iter()
        .any(|magic| bytes.starts_with(magic))
}

/// Go writes about the build at an even address: the mark, and the version 32 bytes after. The mark
/// alone may be in any program that looks for it.
fn is_go(bytes: &[u8]) -> bool {
    const MARK: &[u8] = b"\xff Go buildinf:";
    let mut from = 0;
    while let Some(at) = find(&bytes[from..], MARK).map(|at| from + at) {
        let version = bytes.get(at + 32..at + 40).unwrap_or_default();
        if at % 16 == 0 && (find(version, b"go1").is_some() || find(version, b"devel").is_some()) {
            return true;
        }
        from = at + 1;
    }
    false
}

/// Whether a program of macOS names the files its lines are in, or holds them itself. None — it is
/// put together in a way that isn't read here.
fn mach_lines(bytes: &[u8]) -> Option<bool> {
    const SEGMENT: u32 = 0x19;
    const SYMBOLS: u32 = 2;
    /// The mark of a symbol that names an object file.
    const OBJECT: u8 = 0x66;
    let number = |at: usize| {
        let four = bytes.get(at..at.checked_add(4)?)?;
        Some(u32::from_le_bytes(four.try_into().ok()?))
    };
    if !bytes.starts_with(&[0xcf, 0xfa, 0xed, 0xfe]) {
        return None;
    }
    let mut at = 32;
    for _ in 0..number(16)? {
        let (command, size) = (number(at)?, number(at + 4)? as usize);
        if command == SEGMENT && bytes.get(at + 8..at + 15)? == b"__DWARF" {
            return Some(true);
        }
        if command == SYMBOLS {
            let (from, count) = (number(at + 8)? as usize, number(at + 12)? as usize);
            let table = bytes.get(from..from.checked_add(count.checked_mul(16)?)?)?;
            return Some(
                table
                    .as_chunks::<16>()
                    .0
                    .iter()
                    .any(|symbol| symbol[4] == OBJECT),
            );
        }
        at = at.checked_add(size.max(8))?;
    }
    Some(false)
}

fn find(bytes: &[u8], what: &[u8]) -> Option<usize> {
    let first = *what.first()?;
    let mut from = 0;
    while let Some(at) = bytes[from..].iter().position(|byte| *byte == first) {
        let at = from + at;
        if bytes[at..].starts_with(what) {
            return Some(at);
        }
        from = at + 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_names_its_interpreter() {
        for (line, name) in [
            ("/usr/bin/env node\nx", "node"),
            ("/usr/bin/env -S LANG=C python3 -u", "python3"),
            ("/p/.venv/bin/python3.12", "python3.12"),
            (" /bin/sh -e", "sh"),
            ("", ""),
        ] {
            assert_eq!(interpreter(line.as_bytes()), name, "{line}");
        }
    }

    #[test]
    fn a_program_of_go_has_its_version_after_the_mark() {
        let mut bytes = vec![0; 64];
        bytes[16..30].copy_from_slice(b"\xff Go buildinf:");
        assert!(!is_go(&bytes), "only the mark");
        bytes[48..55].copy_from_slice(b"\x06go1.27");
        assert!(is_go(&bytes));
        assert!(!is_go(&bytes[1..]), "not in its place");
    }

    #[test]
    fn a_program_of_macos_names_its_objects() {
        let mut bytes = vec![0xcf, 0xfa, 0xed, 0xfe];
        bytes.resize(32, 0);
        bytes[16] = 1;
        for number in [2_u32, 24, 56, 1, 0, 0] {
            bytes.extend(number.to_le_bytes());
        }
        bytes.extend([0; 16]);
        assert_eq!(mach_lines(&bytes), Some(false));
        bytes[60] = 0x66;
        assert_eq!(mach_lines(&bytes), Some(true));
        assert_eq!(mach_lines(&bytes[..50]), None, "cut");
    }
}
