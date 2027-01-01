//! What is about to run, as it is: a card that shows a command must not hide a character of it. The
//! control characters and those that turn, join or space the text unseen get a visible sign.

/// `text` with a sign in place of every character that isn't seen; the line breaks stay.
pub(crate) fn visible(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut before = ' ';
    for c in text.chars() {
        match c {
            '\n' => shown.push(c),
            // The control pictures: ␉, ␍, ␛.
            '\0'..='\u{1f}' => shown.extend(char::from_u32(0x2400 + c as u32)),
            '\u{7f}' => shown.push('␡'),
            // After a picture it says "in color": nothing is hidden.
            '\u{fe0f}' if !before.is_ascii() => shown.push(c),
            c if is_unseen(c) => shown.push_str(&format!("⟨U+{:04X}⟩", c as u32)),
            c => shown.push(c),
        }
        before = c;
    }
    shown
}

/// [`visible`] in one line: a line break is "↵".
pub(crate) fn visible_line(text: &str) -> String {
    visible(text.trim()).replace('\n', "↵")
}

/// Turns the direction of the text, takes no place, or passes for a plain space.
fn is_unseen(c: char) -> bool {
    matches!(c,
        '\u{80}'..='\u{a0}'
        | '\u{ad}'
        | '\u{34f}'
        | '\u{61c}'
        | '\u{115f}'..='\u{1160}'
        | '\u{1680}'
        | '\u{17b4}'..='\u{17b5}'
        | '\u{180b}'..='\u{180f}'
        | '\u{2000}'..='\u{200f}'
        | '\u{2028}'..='\u{202f}'
        | '\u{205f}'..='\u{206f}'
        | '\u{2800}'
        | '\u{3000}'
        | '\u{3164}'
        | '\u{fe00}'..='\u{fe0f}'
        | '\u{feff}'
        | '\u{ffa0}'
        | '\u{fff0}'..='\u{fffb}'
        | '\u{1d173}'..='\u{1d17a}'
        | '\u{e0000}'..='\u{e0fff}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_of_a_command_is_hidden() {
        assert_eq!(visible("echo \u{202e}fdp.exe"), "echo ⟨U+202E⟩fdp.exe");
        assert_eq!(visible("a\u{1b}[8mb\rc\td"), "a␛[8mb␍c␉d");
        assert_eq!(visible("rm\u{a0}-rf\u{200b}"), "rm⟨U+00A0⟩-rf⟨U+200B⟩");
        assert_eq!(visible("a\u{fe0f}"), "a⟨U+FE0F⟩");
        // The empty sign of Braille looks like a space.
        assert_eq!(visible("rm\u{2800}-rf"), "rm⟨U+2800⟩-rf");
    }

    #[test]
    fn what_is_seen_stays() {
        let text = "print(\"Привет, мир\")\nx = 1 # ❤\u{fe0f}";
        assert_eq!(visible(text), text);
        assert_eq!(visible_line(text), text.replace('\n', "↵"));
        assert_eq!(visible_line("one\n"), "one");
    }
}
