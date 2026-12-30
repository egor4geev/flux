use crate::model::source::implementations::{lexer, pairs};
use crate::model::source::{Source, Syntax, TokenKind};

impl<'a> Source<'a> {
    pub(in crate::model) fn read(text: &'a str, syntax: Syntax) -> Self {
        let mut tokens = lexer::tokens(text, syntax);
        pairs::pair(text, &mut tokens);
        Self {
            text,
            tokens,
            lines: line_starts(text),
        }
    }

    pub(in crate::model) fn len(&self) -> usize {
        self.tokens.len()
    }

    pub(in crate::model) fn kind(&self, token: usize) -> Option<TokenKind> {
        self.tokens.get(token).map(|token| token.kind)
    }

    /// The token as it is written.
    pub(in crate::model) fn text(&self, token: usize) -> &'a str {
        self.between(token, token + 1)
    }

    /// The text from one token up to another, that one not included.
    pub(in crate::model) fn between(&self, from: usize, to: usize) -> &'a str {
        let last = to.checked_sub(1).and_then(|last| self.tokens.get(last));
        match (self.tokens.get(from), last) {
            (Some(first), Some(last)) => self.text.get(first.start..last.end).unwrap_or_default(),
            _ => "",
        }
    }

    pub(in crate::model) fn word(&self, token: usize) -> Option<&'a str> {
        (self.kind(token) == Some(TokenKind::Word)).then(|| self.text(token))
    }

    pub(in crate::model) fn is_word(&self, token: usize, word: &str) -> bool {
        self.word(token) == Some(word)
    }

    pub(in crate::model) fn is_text(&self, token: usize) -> bool {
        self.kind(token) == Some(TokenKind::Text)
    }

    pub(in crate::model) fn is_sign(&self, token: usize, sign: u8) -> bool {
        self.kind(token) == Some(TokenKind::Sign(sign))
    }

    /// Whether these signs stand here one after another.
    pub(in crate::model) fn are_signs(&self, token: usize, signs: &str) -> bool {
        signs
            .bytes()
            .enumerate()
            .all(|(index, sign)| self.is_sign(token + index, sign))
    }

    pub(in crate::model) fn opens(&self, token: usize) -> bool {
        matches!(self.kind(token), Some(TokenKind::Sign(b'(' | b'[' | b'{')))
    }

    /// The token that closes the bracket `token`; the number of tokens when nothing does.
    pub(in crate::model) fn close(&self, token: usize) -> usize {
        self.tokens
            .get(token)
            .map_or(self.len(), |token| token.close)
    }

    /// The line the token starts at, from 0.
    pub(in crate::model) fn line(&self, token: usize) -> usize {
        match self.tokens.get(token) {
            Some(token) => self.line_at(token.start),
            None => self.last_line(),
        }
    }

    /// The line the token ends at: a string may take several.
    pub(in crate::model) fn end_line(&self, token: usize) -> usize {
        match self.tokens.get(token) {
            Some(token) => self.line_at(token.end.saturating_sub(1)),
            None => self.last_line(),
        }
    }

    /// The last line with code on it.
    fn last_line(&self) -> usize {
        self.tokens
            .last()
            .map_or(0, |token| self.line_at(token.end.saturating_sub(1)))
    }

    fn line_at(&self, offset: usize) -> usize {
        self.lines.partition_point(|start| *start <= offset)
    }

    /// Of the first token of a line, how far it stands from the edge.
    pub(in crate::model) fn indent(&self, token: usize) -> Option<usize> {
        let before = self.text.get(..self.tokens.get(token)?.start)?.as_bytes();
        let spaces = before
            .iter()
            .rev()
            .take_while(|byte| matches!(byte, b' ' | b'\t' | b'\x0C'))
            .count();
        let edge = before.len() - spaces;
        (edge == 0 || matches!(before[edge - 1], b'\n' | b'\r')).then_some(spaces)
    }
}

/// The same lines as in the editor's text: the line and paragraph separators of Unicode end them
/// too.
fn line_starts(text: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    let mut starts = Vec::new();
    for (at, byte) in bytes.iter().enumerate() {
        match byte {
            b'\n' | 0x0B | 0x0C => starts.push(at + 1),
            b'\r' if bytes.get(at + 1) != Some(&b'\n') => starts.push(at + 1),
            0xC2 if bytes.get(at + 1) == Some(&0x85) => starts.push(at + 2),
            0xE2 if matches!(bytes.get(at + 1..at + 3), Some([0x80, 0xA8 | 0xA9])) => {
                starts.push(at + 3)
            }
            _ => {}
        }
    }
    starts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str, syntax: Syntax) -> Vec<String> {
        let source = Source::read(text, syntax);
        (0..source.len())
            .map(|token| source.text(token).to_string())
            .collect()
    }

    #[test]
    fn rust_strings_characters_and_comments_are_no_code() {
        let text = "/* a /* { */ b */ f('{', '\\'', b'}', '\u{444}') // }\n<'a> r#\"\"{\"# br\"\\\" \"\n}\" r#fn 'b";
        assert_eq!(
            read(text, Syntax::Rust),
            [
                "f",
                "(",
                "'{'",
                ",",
                "'\\''",
                ",",
                "b",
                "'}'",
                ",",
                "'\u{444}'",
                ")",
                "<",
                ">",
                "r#\"\"{\"#",
                "br\"\\\"",
                "\"\n}\"",
                "r#fn"
            ]
        );
    }

    #[test]
    fn javascript_templates_and_expressions_are_whole() {
        let text = "f(`a ${b(`}${1}`, '}')} {`, /[/`]\\/'/g, a / b, 1 / 2) // `\nit's {";
        assert_eq!(
            read(text, Syntax::JavaScript),
            [
                "f",
                "(",
                "`a ${b(`}${1}`, '}')} {`",
                ",",
                "/[/`]\\/'/",
                "g",
                ",",
                "a",
                "/",
                "b",
                ",",
                "1",
                "/",
                "2",
                ")",
                "it",
                "'",
                "s",
                "{"
            ]
        );
    }

    #[test]
    fn python_go_and_c_strings() {
        assert_eq!(
            read(
                "x = rb'''a\n'b' # c''' # d\ny = \"#\" 'open",
                Syntax::Python
            ),
            ["x", "=", "'''a\n'b' # c'''", "y", "=", "\"#\"", "'", "open"]
        );
        assert_eq!(
            read("a := `\\` + \"\\\"`\" /* ` */ '\"'", Syntax::Go),
            ["a", ":", "=", "`\\`", "+", "\"\\\"`\"", "'\"'"]
        );
        assert_eq!(
            read(
                "#define A { \\\n {\nR\"x(\")\" )x\" 1'000 L'{' #",
                Syntax::C
            ),
            [
                "#define A { \\\n {",
                "R\"x(\")\" )x\"",
                "1'000",
                "L",
                "'{'",
                "#"
            ]
        );
    }

    #[test]
    fn brackets_know_their_ends_and_lines_are_the_editors() {
        let source = Source::read("a {\r\n (\u{2028} }\n\u{c} ) [", Syntax::Go);
        assert_eq!(source.close(1), 3);
        // Nothing closes it before the block ends.
        assert_eq!(source.close(2), 3);
        assert_eq!(source.close(5), 6);
        assert_eq!((source.line(1), source.line(3)), (0, 2));
        assert_eq!((source.line(4), source.line(99)), (4, 4));
    }

    #[test]
    fn whatever_is_cut_short_is_read() {
        let texts = [
            "`${`${",
            "\"",
            "'",
            "'\\",
            "r#\"",
            "r##",
            "/*",
            "/",
            "`\\",
            "`${'",
            "/[",
            "b'",
            "#",
            "R\"(",
            "'''",
            "\u{feff}",
            "\\",
            "'\u{444}",
            "R\"\u{444}(",
            "((((",
            "}}}}",
            "#[",
            "\0",
        ];
        for text in texts {
            for syntax in [
                Syntax::Rust,
                Syntax::JavaScript,
                Syntax::Python,
                Syntax::Go,
                Syntax::C,
            ] {
                let source = Source::read(text, syntax);
                assert!(source.len() <= text.len(), "{text}");
            }
        }
    }
}
