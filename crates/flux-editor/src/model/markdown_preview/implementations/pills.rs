//! Room in a text for the backdrops of its code and keys.

use std::borrow::Cow;

use gpui::Rgba;

use crate::model::markdown_preview::Pill;
use flux_base::markdown::Span;

/// The space a backdrop takes beside its text, in pixels, and what stands for it in the text: no-break
/// spaces, so that a line never breaks between a code and the edge of its backdrop. Their width in
/// the interface font is about the same at the size of the text.
pub const PILL_INSET: f32 = 5.;

const ROOM: &str = "\u{202f}\u{202f}\u{202f}";

/// The side of a color's swatch.
pub const SWATCH_SIZE: f32 = 10.;

/// Before a color: the edge, the swatch and a gap as wide as the edge.
const SWATCH_ROOM: &str =
    "\u{202f}\u{202f}\u{202f}\u{202f}\u{202f}\u{202f}\u{202f}\u{202f}\u{202f}\u{202f}\u{202f}";

/// The spans with room around each code and key, and where those are. A text without them stays as it is.
pub fn with_pills(spans: &[Span]) -> (Cow<'_, [Span]>, Vec<Pill>) {
    let is_pill = |span: &Span| !span.text.is_empty() && (span.style.code || span.style.kbd);
    if !spans.iter().any(is_pill) {
        return (Cow::Borrowed(spans), Vec::new());
    }
    let mut padded = Vec::with_capacity(spans.len() + 2);
    let mut pills = Vec::new();
    let (mut at, mut line) = (0, 0);
    let mut push = |span: Span| {
        let start = at;
        at += span.text.len();
        if let Some(end) = span.text.rfind('\n') {
            line = start + end + 1;
        }
        padded.push(span);
        (start, line)
    };
    let room = |text: &str| Span {
        text: text.to_string(),
        style: Default::default(),
        target: None,
    };
    for span in spans {
        if !is_pill(span) {
            push(span.clone());
            continue;
        }
        let swatch = span.style.code.then(|| color(&span.text)).flatten();
        push(room(if swatch.is_some() { SWATCH_ROOM } else { ROOM }));
        let (start, line) = push(span.clone());
        push(room(ROOM));
        pills.push(Pill {
            range: start..start + span.text.len(),
            line,
            key: span.style.kbd,
            swatch,
        });
    }
    (Cow::Owned(padded), pills)
}

/// The color a code spells in full: `#89B4E2`, or with its opacity. The short forms are left alone: `#123` is
/// more often the number of an issue.
fn color(code: &str) -> Option<Rgba> {
    matches!(code.len(), 7 | 9)
        .then(|| Rgba::try_from(code).ok())
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_base::markdown::parse_inline_document;

    fn text(spans: &[Span]) -> String {
        spans.iter().map(|span| span.text.as_str()).collect()
    }

    #[test]
    fn code_and_keys_get_room_and_know_their_place() {
        let spans = parse_inline_document("Press <kbd>⌘</kbd> in `main()` now");
        let (padded, pills) = with_pills(&spans);
        let padded = text(&padded);
        assert_eq!(
            padded,
            format!("Press {ROOM}⌘{ROOM} in {ROOM}main(){ROOM} now")
        );
        let shown: Vec<_> = pills
            .iter()
            .map(|pill| (&padded[pill.range.clone()], pill.key, pill.swatch))
            .collect();
        assert_eq!(shown, [("⌘", true, None), ("main()", false, None)]);
    }

    #[test]
    fn a_text_without_code_is_borrowed() {
        let spans = parse_inline_document("Plain **words** and [a link](https://example.com)");
        let (padded, pills) = with_pills(&spans);
        assert!(matches!(padded, Cow::Borrowed(_)));
        assert!(pills.is_empty());
    }

    #[test]
    fn only_a_whole_color_gets_a_swatch() {
        let swatch = |code: &str| {
            let spans = parse_inline_document(&format!("`{code}`"));
            let (padded, pills) = with_pills(&spans);
            assert_eq!(
                text(&padded).starts_with(SWATCH_ROOM),
                pills[0].swatch.is_some()
            );
            pills[0].swatch
        };
        assert_eq!(swatch("#89B4E2"), Some(gpui::rgb(0x89b4e2)));
        assert_eq!(swatch("#89b4e280"), Some(gpui::rgba(0x89b4e280)));
        // The number of an issue, a name, a wrong digit.
        assert_eq!(swatch("#123"), None);
        assert_eq!(swatch("palette"), None);
        assert_eq!(swatch("#89B4EG"), None);
    }

    #[test]
    fn a_pill_knows_the_line_it_is_in() {
        let spans = [
            Span {
                text: "one\ntwo ".into(),
                style: Default::default(),
                target: None,
            },
            parse_inline_document("`three`").remove(0),
        ];
        let (padded, pills) = with_pills(&spans);
        assert_eq!(&text(&padded)[pills[0].line..][..3], "two");
    }
}
