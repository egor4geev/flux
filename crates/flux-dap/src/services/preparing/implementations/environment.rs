//! The variables of a process, as `env` and cargo tell them.

use std::path::Path;

/// What cargo puts in the place of its program ([`runner`]) tells whose variables they are.
const BEGIN: &str = "flux-begin\0";
const END: &str = "\0flux-end\0";
const PROGRAM: &str = "flux-program ";

/// What `env -0` prints, or `env` where it knows no `-0`: then a line that names no variable goes on
/// with the value before it.
pub(in crate::services::preparing) fn read(said: &str) -> Vec<(String, String)> {
    if said.contains('\0') {
        let pairs = said.split('\0').filter_map(|pair| {
            let (key, value) = pair.split_once('=')?;
            // What a profile prints comes before the first of them.
            let key = key.rsplit('\n').next()?;
            Some((key.to_string(), value.to_string()))
        });
        return pairs.collect();
    }
    let mut read: Vec<(String, String)> = Vec::new();
    for line in said.lines() {
        match (
            line.split_once('=').filter(|(key, _)| is_name(key)),
            read.last_mut(),
        ) {
            (Some((key, value)), _) => read.push((key.to_string(), value.to_string())),
            (None, Some((_, value))) => {
                value.push('\n');
                value.push_str(line);
            }
            (None, None) => {}
        }
    }
    read
}

/// `ProgramFiles(x86)` is a name, too, and bash calls its functions `BASH_FUNC_name%%`.
fn is_name(key: &str) -> bool {
    let known = |c: char| c.is_alphanumeric() || "_%().-".contains(c);
    key.starts_with(|c: char| c.is_alphabetic() || c == '_') && key.chars().all(known)
}

/// A program for cargo to start in the place of its own: it prints the variables it has been given,
/// and the name of the program. No word has a space in it: they may have to be written in one line,
/// which cargo cuts at the spaces.
pub(in crate::services::preparing) fn runner() -> Vec<&'static str> {
    if cfg!(windows) {
        // Such words come to `cmd` without quotes. What cargo adds, the program, ends the line.
        // Without `/u` the letters another code page has would come as question marks.
        return vec!["cmd", "/d", "/u", "/c", "set&echo", "flux-program"];
    }
    let script = "printf${IFS}'flux-begin\\0%s\\0'${IFS}\"$0\";\
                  (/usr/bin/env${IFS}-0)2>/dev/null||/usr/bin/env;\
                  printf${IFS}'\\0flux-end\\0'";
    vec!["/bin/sh", "-c", script]
}

/// What the [`runner`]s have printed, as text.
pub(in crate::services::preparing) fn text(said: &[u8]) -> String {
    match cfg!(windows) {
        true => utf_16(said),
        false => String::from_utf8_lossy(said).into_owned(),
    }
}

fn utf_16(said: &[u8]) -> String {
    let (units, _) = said.as_chunks();
    let units = units.iter().map(|unit| u16::from_le_bytes(*unit));
    char::decode_utf16(units)
        .map(|it| it.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// The variables `program` was to be given, out of the [`text`] of the [`runner`]s: cargo may have
/// started several.
pub(in crate::services::preparing) fn given(
    said: &str,
    program: &Path,
) -> Option<Vec<(String, String)>> {
    let name = program.file_name()?.to_str()?;
    if let Some((_, rest)) = said.split_once(BEGIN) {
        let mut sections = rest.split(BEGIN).filter_map(|it| it.split_once('\0'));
        let (_, told) = sections.find(|(path, _)| path.rsplit('/').next() == Some(name))?;
        return Some(read(told.split(END).next()?));
    }
    let mut lines = String::new();
    for line in said.lines() {
        match line.strip_prefix(PROGRAM) {
            Some(path) if path.contains(name) => return Some(read(&lines)),
            Some(_) => lines.clear(),
            None => {
                lines.push_str(line);
                lines.push('\n');
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(all: &[(&str, &str)]) -> Vec<(String, String)> {
        let pairs = all.iter();
        pairs
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
    }

    #[test]
    fn both_kinds_of_env_are_read() {
        assert_eq!(
            read("Welcome\nA=1\0B=x\ny=2\0C=\0"),
            pairs(&[("A", "1"), ("B", "x\ny=2"), ("C", "")])
        );
        assert_eq!(
            read("Welcome\nA=1\nB=first\n  second line = 2\n\nPATH=/bin:/usr/bin\n"),
            pairs(&[
                ("A", "1"),
                ("B", "first\n  second line = 2\n"),
                ("PATH", "/bin:/usr/bin")
            ])
        );
        assert!(read("").is_empty());
    }

    #[test]
    fn the_program_among_several_is_found() {
        let program = Path::new("target/debug/deps/launch-1a");
        let section = |path: &str, env: &str| format!("noise{BEGIN}{path}\0{env}{END}");
        let first = section("/t/debug/deps/app-2b", "A=0\0");
        for env in ["A=1\0B=2\0", "A=1\nB=2\n"] {
            let said = format!("{first}{}", section("/t/debug/deps/launch-1a", env));
            assert_eq!(
                given(&said, program),
                Some(pairs(&[("A", "1"), ("B", "2")]))
            );
        }
        assert_eq!(given(&first, program), None);
        let said = "A=0\r\nflux-program C:\\t\\app-2b.exe\r\nA=1\r\nB=2\r\n\
                    flux-program \"C:\\my t\\launch-1a.exe\" --bench\r\n";
        assert_eq!(given(said, program), Some(pairs(&[("A", "1"), ("B", "2")])));
    }

    #[test]
    fn cmd_speaks_in_utf_16() {
        let said = "NAME=Егор 🌍\r\nflux-program C:\\Проекты\\игра.exe\r\n";
        let bytes: Vec<u8> = said.encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(
            given(&utf_16(&bytes), Path::new("игра.exe")),
            Some(pairs(&[("NAME", "Егор 🌍")]))
        );
        assert_eq!(utf_16(b"a\0\x01"), "a", "half a letter at the end");
    }

    #[test]
    fn the_runner_fits_in_one_line() {
        let spaced = |word: &&str| word.contains(char::is_whitespace);
        assert!(!runner().iter().any(spaced));
    }

    #[test]
    #[cfg(unix)]
    fn the_runner_tells_what_it_was_given() {
        let runner = runner();
        let mut command = std::process::Command::new(runner[0]);
        command
            .args(&runner[1..])
            .arg("/t/app")
            .arg("x")
            .env("FLUX_TWO", "a\nb=c");
        let said = String::from_utf8(command.output().unwrap().stdout).unwrap();
        let given = given(&said, Path::new("/t/app")).unwrap();
        assert!(
            given.contains(&("FLUX_TWO".into(), "a\nb=c".into())),
            "{given:?}"
        );
    }
}
