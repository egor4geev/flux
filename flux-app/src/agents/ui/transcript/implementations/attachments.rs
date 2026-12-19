/// The start of an attachment's text for its chip's tooltip.
pub(in crate::agents::ui::transcript) fn attachment_preview(text: &str) -> String {
    const MAX_LINES: usize = 12;
    const MAX_CHARS: usize = 600;
    let mut preview = String::new();
    for (index, line) in text.lines().enumerate() {
        if index == MAX_LINES || preview.chars().count() + line.chars().count() > MAX_CHARS {
            preview.push('…');
            break;
        }
        if index > 0 {
            preview.push('\n');
        }
        preview.push_str(line);
    }
    preview
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_attachments_tooltip_is_its_start() {
        assert_eq!(attachment_preview("a\nb"), "a\nb");
        let long: String = (0..20).map(|n| format!("line {n}\n")).collect();
        let preview = attachment_preview(&long);
        assert_eq!(preview.lines().count(), 12);
        assert!(preview.ends_with('…'));
    }
}
