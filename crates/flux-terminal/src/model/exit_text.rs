//! How a program ended, in words.

use flux_base::i18n::{tr, trf};

/// The line under the output of a program that has ended; no code — a signal ended it.
pub(crate) fn exit_text(code: Option<i32>) -> String {
    match code {
        Some(code) => trf("Process finished with exit code {0}", &[&code]),
        None => tr("Process terminated").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_names_the_code_or_the_signal() {
        assert_eq!(exit_text(Some(1)), "Process finished with exit code 1");
        assert_eq!(exit_text(Some(0)), "Process finished with exit code 0");
        assert_eq!(exit_text(None), "Process terminated");
    }
}
