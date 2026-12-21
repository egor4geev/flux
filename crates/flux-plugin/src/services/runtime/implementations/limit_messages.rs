//! What a stopped plugin says: the limit in words, the first line of an error, a panic.

use std::time::Duration;

/// "10 s", "300 ms".
pub(in crate::services::runtime) fn seconds(duration: Duration) -> String {
    if duration < Duration::from_secs(1) {
        format!("{} ms", duration.as_millis())
    } else if duration.subsec_millis() == 0 {
        format!("{} s", duration.as_secs())
    } else {
        format!("{:.1} s", duration.as_secs_f64())
    }
}

pub(in crate::services::runtime) fn first_line(err: &wasmtime::Error) -> String {
    err.to_string()
        .lines()
        .next()
        .unwrap_or("unknown error")
        .to_string()
}

/// The message of a Rust panic from its output: the lines between "… panicked at …:" and the
/// `RUST_BACKTRACE` note.
pub(in crate::services::runtime) fn panic_message(output: &[String]) -> Option<String> {
    let start = output
        .iter()
        .rposition(|line| line.contains(" panicked at "))?;
    let message: Vec<&str> = output[start + 1..]
        .iter()
        .map(|line| line.trim())
        .take_while(|line| !line.starts_with("note: "))
        .filter(|line| !line.is_empty())
        .collect();
    (!message.is_empty()).then(|| message.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panic_messages() {
        let output: Vec<String> = [
            "thread '<unnamed>' panicked at src/lib.rs:28:17:",
            "index out of bounds: the len is 0 but the index is 3",
            "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace",
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(
            panic_message(&output).as_deref(),
            Some("index out of bounds: the len is 0 but the index is 3")
        );
        assert_eq!(panic_message(&["just output".to_string()]), None);
    }

    #[test]
    fn limits_in_words() {
        assert_eq!(seconds(Duration::from_secs(10)), "10 s");
        assert_eq!(seconds(Duration::from_millis(300)), "300 ms");
        assert_eq!(seconds(Duration::from_millis(1500)), "1.5 s");
    }
}
