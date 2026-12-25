use flux_plugin::api::ui::{Delivery, Message};

/// An emoji as it is drawn: a lone symbol whose text form is the default ("❤", as Telegram names
/// the reaction) with the emoji form's selector — a red heart, not a black one. The events keep
/// the plugin's own string.
pub(in crate::ui::conversation::reactions) fn shown(emoji: &str) -> String {
    let mut chars = emoji.chars();
    match (chars.next(), chars.next()) {
        (Some(symbol), None) if (symbol as u32) < 0x1F000 => format!("{symbol}\u{FE0F}"),
        _ => emoji.to_string(),
    }
}

/// A message the user may react to: not an advertisement, not a line of the chat itself, nor one
/// that hasn't gone.
pub(in crate::ui::conversation::reactions) fn reacts(message: &Message) -> bool {
    message.sponsored.is_none()
        && !matches!(message.delivery, Some(Delivery::Sending | Delivery::Failed))
        && !matches!(
            message.parts.first(),
            Some(flux_plugin::api::ui::MessagePart::Notice(_))
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lone_symbol_is_drawn_as_an_emoji() {
        assert_eq!(shown("❤"), "❤\u{FE0F}");
        assert_eq!(shown("🔥"), "🔥");
        assert_eq!(shown("❤\u{FE0F}"), "❤\u{FE0F}");
        assert_eq!(shown("👍🏽"), "👍🏽");
    }
}
