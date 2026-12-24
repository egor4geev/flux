//! Documentation in a popup: code without a frame of its own, prose under it.

use flux_base::api::CodeBlock;
use flux_base::display::{display_line, text_runs};
use flux_base::markdown::{self, Block};
use flux_base::theme::{self, Theme};
use flux_core::Rope;
use gpui::prelude::*;
use gpui::{Div, StyledText, TextRun, div, font, px};

/// Size of code in a popup.
const CODE_SIZE: f32 = 12.5;

/// The blocks as a column: signatures and examples in the code font right on the popup, prose
/// quieter than the code. Web links and the plugins' links click.
pub(in crate::ui) fn documentation(blocks: &[Block], theme: &Theme) -> Div {
    let ui = theme.ui;
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_1p5()
        .text_size(px(theme::TEXT_SM))
        .children(blocks.iter().enumerate().map(|(index, block)| {
            // An id of its own: the links' ids count from the start of what is rendered.
            let part = div().id(("documentation", index)).min_w_0();
            match block {
                Block::Code(block) => part
                    .font_family(theme::code_font())
                    .text_size(px(CODE_SIZE))
                    .child(code(block, theme)),
                block => part.child(markdown::render(
                    std::slice::from_ref(block),
                    ui.text_soft,
                    theme,
                )),
            }
        }))
}

/// A piece of code with its syntax colors (plain until it is highlighted).
fn code(block: &CodeBlock, theme: &Theme) -> StyledText {
    let text = Rope::from_str(&block.text);
    let base = TextRun {
        len: 0,
        font: font(theme::code_font()),
        color: theme.ui.foreground,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let mut display = String::with_capacity(block.text.len());
    let mut runs = Vec::new();
    for line in 0..text.len_lines() {
        if line > 0 {
            display.push('\n');
            runs.push(TextRun {
                len: 1,
                ..base.clone()
            });
        }
        let (line_text, char_to_byte) = display_line(&text, line);
        let spans = block.highlights.get(line).map_or(&[][..], Vec::as_slice);
        runs.extend(text_runs(spans, &char_to_byte, &base, |scope| {
            theme.syntax_style(scope)
        }));
        display.push_str(&line_text);
    }
    StyledText::new(display).with_runs(runs)
}
