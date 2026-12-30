/// Keep numeric SGR only. Project hyperlinks are added after this step. Never copy a partial escape into the terminal.
pub(crate) fn clean(text: &str, styled: bool) -> String {
    let mut result = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let version = line
            .trim_end_matches(['\r', '\n'])
            .rsplit('\r')
            .next()
            .unwrap_or_default();
        let mut chars = version.chars();
        while let Some(c) = chars.next() {
            let kind = match c {
                '\x1b' => {
                    let Some(k) = chars.next() else { break };
                    k
                }
                '\u{9b}' => '[',
                '\u{9d}' => ']',
                '\u{90}' | '\u{98}' | '\u{9e}' | '\u{9f}' => 'P',
                _ => {
                    if c == '\t' || !c.is_control() {
                        result.push(c)
                    }
                    continue;
                }
            };
            let rest = chars.as_str();
            match kind {
                '[' => {
                    let Some(end) = rest.find(|c| ('@'..='~').contains(&c)) else {
                        break;
                    };
                    let (params, after) = rest.split_at(end);
                    if styled
                        && after.starts_with('m')
                        && params
                            .bytes()
                            .all(|c| c.is_ascii_digit() || matches!(c, b';' | b':'))
                    {
                        result.push_str("\x1b[");
                        result.push_str(params);
                        result.push('m');
                    }
                    chars = after[1..].chars();
                }
                ']' | 'P' | 'X' | '^' | '_' => {
                    let Some(end) = rest.find(['\x07', '\x1b', '\u{9c}']) else {
                        break;
                    };
                    let (_, after) = rest.split_at(end);
                    let Some(after) = after
                        .strip_prefix(['\x07', '\u{9c}'])
                        .or_else(|| after.strip_prefix("\x1b\\"))
                    else {
                        break;
                    };
                    chars = after.chars();
                }
                _ => {}
            }
        }
        if line.ends_with('\n') {
            result.push('\n')
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_color_survives_untrusted_output() {
        let text = "first\rnext\x1b]0;title\x07\x1b]52;c;x\x1b\\\x1b[2J\x1b[2A\x07\x1b[31mred\x1b[0m\x1b]8;;file:///a\x1b\\x\x1b]8;;\x07\x1b]0;lost";
        assert_eq!(clean(text, false), "nextredx");
        assert_eq!(clean(text, true), "next\x1b[31mred\x1b[0mx");
        assert_eq!(
            clean(
                "\u{9d}52;hidden\u{9c}\u{9b}2J\x1bPstuff\x1b\\\x1b_thing\x1b\\ok",
                true
            ),
            "ok"
        );
        assert_eq!(clean("ok\x1b[12", true), "ok");
    }
}
