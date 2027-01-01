/// What a string of JavaScript or Go says, without its quotes and escapes. `raw`: it has none.
pub(in crate::model) fn unquote(text: &str, raw: bool) -> String {
    let mut inside = text.chars();
    inside.next();
    inside.next_back();
    if raw || !text.contains('\\') {
        return inside.collect();
    }
    let mut out = String::with_capacity(text.len());
    while let Some(char) = inside.next() {
        if char != '\\' {
            out.push(char);
            continue;
        }
        match inside.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('b') => out.push('\u{8}'),
            Some('f') => out.push('\u{c}'),
            Some('v') => out.push('\u{b}'),
            Some('a') => out.push('\u{7}'),
            Some('0') => out.push('\0'),
            Some('x') => out.push(by_number(&mut inside, 2)),
            Some('u') if inside.as_str().starts_with('{') => {
                inside.next();
                let digits: String = inside.by_ref().take_while(|char| *char != '}').collect();
                out.push(character(&digits));
            }
            Some('u') => out.push(by_number(&mut inside, 4)),
            Some('U') => out.push(by_number(&mut inside, 8)),
            // The string goes on at the next line.
            Some('\n') | None => {}
            Some(other) => out.push(other),
        }
    }
    out
}

fn by_number(chars: &mut std::str::Chars<'_>, length: usize) -> char {
    let digits: String = chars.by_ref().take(length).collect();
    match digits.len() == length {
        true => character(&digits),
        false => char::REPLACEMENT_CHARACTER,
    }
}

fn character(digits: &str) -> char {
    u32::from_str_radix(digits, 16)
        .ok()
        .and_then(char::from_u32)
        .unwrap_or(char::REPLACEMENT_CHARACTER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_are_read() {
        for (text, says) in [
            ("'don\\'t'", "don't"),
            ("\"a\\tb\\u00e9\\x41\"", "a\tb\u{e9}A"),
            ("`\\u{1F680}\\``", "\u{1F680}`"),
            ("'\\", ""),
            ("'\\u12", "\u{fffd}"),
            ("'", ""),
        ] {
            assert_eq!(unquote(text, false), says, "{text}");
        }
        assert_eq!(unquote("`a\\d`", true), "a\\d");
    }
}
