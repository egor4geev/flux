use crate::model::markdown::{
    HtmlInline, InlineIndex, Span, SpanStyle, decode_entities, inline_range,
};

impl HtmlInline {
    /// Applies the element: spans for its content up to the closing tag (`<kbd>…</kbd>`), the
    /// `alt` of an image, nothing for a lone tag. Returns where the text goes on.
    pub(in crate::model::markdown) fn apply(
        self,
        chars: &[char],
        index: &InlineIndex,
        style: SpanStyle,
        spans: &mut Vec<Span>,
        text: &mut String,
        depth: usize,
    ) -> usize {
        let tag = self.tag;
        let Some(close) = self.close else {
            // A closing tag, or an element without content: an image reads as its description.
            if tag.name == "img"
                && let Some(alt) = tag.attribute("alt").filter(|alt| !alt.trim().is_empty())
            {
                text.push_str(alt.trim());
            }
            return tag.end;
        };
        let inner = tag.end..close.0;
        match tag.name.as_str() {
            "kbd" => {
                let key: String = chars[inner].iter().collect();
                // Keys side by side (<kbd>⇧</kbd><kbd>⌘</kbd>) stay apart.
                if spans.last().is_some_and(|span| span.style.kbd) {
                    spans.push(Span::plain("\u{2009}"));
                }
                spans.push(Span {
                    text: decode_entities(key.trim()),
                    style: SpanStyle { kbd: true, ..style },
                    target: None,
                });
            }
            "a" => {
                let target = tag.attribute("href").map(str::to_string);
                let mut label = Vec::new();
                inline_range(
                    chars,
                    inner,
                    index,
                    SpanStyle {
                        link: true,
                        ..style
                    },
                    &mut label,
                    true,
                    depth + 1,
                );
                for span in &mut label {
                    span.target = target.clone();
                }
                spans.extend(label);
            }
            name => {
                let inner_style = match name {
                    "b" | "strong" => SpanStyle {
                        bold: true,
                        ..style
                    },
                    "i" | "em" | "cite" | "dfn" | "var" => SpanStyle {
                        italic: true,
                        ..style
                    },
                    "code" | "tt" | "samp" => SpanStyle {
                        code: true,
                        ..style
                    },
                    "s" | "del" | "strike" => SpanStyle {
                        strike: true,
                        ..style
                    },
                    _ => style,
                };
                inline_range(chars, inner, index, inner_style, spans, true, depth + 1);
            }
        }
        text.clear();
        close.1
    }
}
