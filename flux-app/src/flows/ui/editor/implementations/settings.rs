use flux_flow::{AgentCandidate, QuietHours};

pub(in crate::flows::ui::editor) fn split_csv(text: &str) -> Vec<String> {
    text.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

pub(in crate::flows::ui::editor) fn apply_reserve_override(
    agents: &mut [AgentCandidate],
    current_text: &str,
    initial_text: &str,
) {
    if current_text.trim() == initial_text.trim() {
        return;
    }
    let reserve_5h = current_text.trim().parse::<u8>().unwrap_or(25).min(95);
    for cand in agents {
        cand.reserve_5h_pct = reserve_5h;
    }
}

fn parse_hm(text: &str) -> Option<(u8, u8)> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (h, m) = trimmed.split_once(':')?;
    let hour = h.trim().parse::<u8>().ok()?;
    let minute = m.trim().parse::<u8>().ok()?;
    (hour <= 23 && minute <= 59).then_some((hour, minute))
}

pub(in crate::flows::ui::editor) fn parse_quiet_hours(
    start: &str,
    end: &str,
) -> Option<QuietHours> {
    let (sh, sm) = parse_hm(start)?;
    let (eh, em) = parse_hm(end)?;
    Some(QuietHours {
        start_hour: sh,
        start_minute: sm,
        end_hour: eh,
        end_minute: em,
    })
}

pub(in crate::flows::ui) fn has_invalid_quiet_hours(start: &str, end: &str) -> bool {
    let s = start.trim();
    let e = end.trim();
    if s.is_empty() && e.is_empty() {
        return false;
    }
    parse_quiet_hours(s, e).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quiet_hours_cleanly() {
        assert_eq!(
            parse_quiet_hours("23:00", "09:30"),
            Some(QuietHours {
                start_hour: 23,
                start_minute: 0,
                end_hour: 9,
                end_minute: 30,
            })
        );
        assert_eq!(parse_quiet_hours("", "09:00"), None);
        assert_eq!(parse_quiet_hours("25:00", "09:00"), None);
    }

    #[test]
    fn unchanged_reserve_preserves_distinct_per_agent_reserves() {
        let mut agents = crate::flows::templates::default_candidates(&[]);
        assert_eq!(agents[0].reserve_5h_pct, 25);
        assert_eq!(agents[1].reserve_5h_pct, 20);

        apply_reserve_override(&mut agents, "25", "25");
        assert_eq!(agents[0].reserve_5h_pct, 25);
        assert_eq!(agents[1].reserve_5h_pct, 20);

        apply_reserve_override(&mut agents, "30", "25");
        assert_eq!(agents[0].reserve_5h_pct, 30);
        assert_eq!(agents[1].reserve_5h_pct, 30);

        apply_reserve_override(&mut agents, "120", "25");
        assert_eq!(agents[0].reserve_5h_pct, 95);
    }
}
