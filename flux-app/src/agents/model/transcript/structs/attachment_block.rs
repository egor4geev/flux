/// A file name's extension for a picture's media type.
/// What a plugin's Claude session sends before the message (part 10.3, `claude.new-session`):
/// `<attachment name="TRACK-142">…</attachment>` — a chip above the bubble, not text in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::agents) struct AttachmentBlock<'a> {
    pub label: &'a str,
    pub text: &'a str,
}
