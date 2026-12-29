use gpui::Pixels;

/// Cached visual-line collapse measurement for a mailbox message.
#[derive(Clone, Copy, Debug)]
pub(in crate::ui::transcript) struct MailMeasure {
    pub(in crate::ui::transcript) text_len: usize,
    pub(in crate::ui::transcript) collapsed_height: Option<Pixels>,
}
