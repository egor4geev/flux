use flux_plugin::api::ui::{Message, MessagePart};

use crate::plugins::ui::conversation::view::civil_date;

/// A message that can be selected: neither a notice nor an advertisement.
pub(in crate::plugins::ui::conversation) fn selectable(message: &Message) -> bool {
    message.sponsored.is_none() && !matches!(message.parts.first(), Some(MessagePart::Notice(_)))
}

/// The selected messages' text, as Telegram copies them: each one's author and time
/// ("Anna, [19.11.2026 14:32]") over its text, a blank line between them. `messages`: (the author,
/// the local time in seconds since 1970, the text).
pub(in crate::plugins::ui::conversation) fn copied_text(
    messages: &[(String, i64, String)],
) -> String {
    messages
        .iter()
        .map(|(author, local, text)| {
            let (year, month, day) = civil_date(local.div_euclid(86_400));
            let minutes = local.rem_euclid(86_400) / 60;
            format!(
                "{author}, [{day:02}.{month:02}.{year} {}:{:02}]\n{text}",
                minutes / 60,
                minutes % 60
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::ui::conversation::selecting::Selecting;
    use flux_plugin::api::ui::{MessageAuthor, RichSpan};
    use std::collections::HashMap;

    fn text(id: &str, order: u64) -> Message {
        let mut message = notice(id, order);
        message.parts = vec![MessagePart::Text(vec![span(&format!("text {id}"))])];
        message
    }

    fn notice(id: &str, order: u64) -> Message {
        Message {
            id: id.to_string(),
            order,
            date: 1_763_550_000 + order as i64 * 86_400,
            outgoing: false,
            author: None,
            edited: false,
            delivery: None,
            forwarded: None,
            reply: None,
            parts: vec![MessagePart::Notice(vec![span("joined")])],
            reactions: Vec::new(),
            actions: None,
            views: None,
            topic: None,
            sponsored: None,
            keyboard: Vec::new(),
        }
    }

    fn span(text: &str) -> RichSpan {
        RichSpan {
            text: text.to_string(),
            bold: false,
            italic: false,
            underline: false,
            strikethrough: false,
            code: false,
            spoiler: false,
            highlight: false,
            link: None,
        }
    }

    /// m1 m2 (a notice) m3 m4 (an ad) m5, a day apart each.
    fn feed() -> (Vec<String>, HashMap<String, Message>) {
        let mut messages = vec![
            text("m1", 1),
            notice("m2", 2),
            text("m3", 3),
            text("m4", 4),
            text("m5", 5),
        ];
        messages[3].sponsored = Some("Ad".into());
        let order = messages.iter().map(|m| m.id.clone()).collect();
        (
            order,
            messages.into_iter().map(|m| (m.id.clone(), m)).collect(),
        )
    }

    fn chosen(selecting: &Selecting, order: &[String]) -> Vec<String> {
        selecting.in_order(order)
    }

    #[test]
    fn a_click_selects_and_clears_and_a_shift_click_selects_the_run() {
        let (order, messages) = feed();
        let mut selecting = Selecting::default();
        selecting.click("m5", false, &order, &messages);
        selecting.click("m3", false, &order, &messages);
        assert_eq!(chosen(&selecting, &order), ["m3", "m5"]);
        selecting.click("m5", false, &order, &messages);
        assert_eq!(chosen(&selecting, &order), ["m3"]);
        // ⇧-click from m5 (clicked last) back to m1, across the days: the notice and the ad stay
        // out.
        selecting.click("m5", false, &order, &messages);
        selecting.click("m1", true, &order, &messages);
        assert_eq!(chosen(&selecting, &order), ["m1", "m3", "m5"]);
        // A ⇧-click never clears.
        selecting.click("m3", true, &order, &messages);
        assert_eq!(chosen(&selecting, &order), ["m1", "m3", "m5"]);
    }

    #[test]
    fn notices_and_ads_cant_be_selected() {
        let (order, messages) = feed();
        let mut selecting = Selecting::default();
        selecting.click("m2", false, &order, &messages);
        selecting.click("m4", false, &order, &messages);
        assert!(selecting.chosen.is_empty());
        // A ⇧-click without a message clicked before is a click.
        selecting.click("m3", true, &order, &messages);
        assert_eq!(chosen(&selecting, &order), ["m3"]);
        selecting.all(&order, &messages);
        assert_eq!(chosen(&selecting, &order), ["m1", "m3", "m5"]);
        selecting.forget("m3");
        assert_eq!(chosen(&selecting, &order), ["m1", "m5"]);
    }

    #[test]
    fn copied_text_has_each_message_under_its_author_and_time() {
        let mut anna = text("m1", 1);
        anna.author = Some(MessageAuthor {
            name: "Anna".into(),
            color: 1,
            avatar: None,
        });
        // 2025-11-19 09:05 and 14:32 (local seconds).
        let morning = 1_763_543_100;
        let copied = copied_text(&[
            ("Anna".into(), morning, "Hi!\nHow are you?".into()),
            ("You".into(), morning + 5 * 3600 + 27 * 60, "Fine".into()),
        ]);
        assert_eq!(
            copied,
            "Anna, [19.11.2025 9:05]\nHi!\nHow are you?\n\nYou, [19.11.2025 14:32]\nFine"
        );
        assert!(selectable(&anna));
    }
}
