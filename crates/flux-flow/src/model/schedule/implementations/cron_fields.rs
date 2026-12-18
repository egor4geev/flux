//! One field of a cron expression: `*`, lists, ranges and steps, Sunday as 0 or 7.

pub(in crate::model::schedule) fn parse_field(
    raw: &str,
    min: usize,
    max: usize,
    wrap_sunday: bool,
) -> Result<Vec<bool>, String> {
    let mut table = vec![false; max + 1];
    let mut any = false;
    for part in raw.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err(format!("Empty cron item in '{raw}'"));
        }
        let (range_str, step) = match part.split_once('/') {
            Some((lhs, rhs)) => {
                let s = rhs
                    .parse::<usize>()
                    .map_err(|_| format!("Invalid cron step '{rhs}'"))?;
                if s == 0 {
                    return Err("Cron step must be >= 1".into());
                }
                (lhs, s)
            }
            None => (part, 1),
        };

        let (start, end) = if range_str == "*" {
            (min, max)
        } else if let Some((a, b)) = range_str.split_once('-') {
            let a_trimmed = a.trim();
            let b_trimmed = b.trim();
            if wrap_sunday && a_trimmed == "7" && b_trimmed == "7" {
                table[0] = true;
                any = true;
                continue;
            }
            let sa = parse_bound(a_trimmed, min, max, wrap_sunday)?;
            let sb = parse_bound(b_trimmed, min, max, wrap_sunday)?;
            if wrap_sunday && b_trimmed == "7" && sa <= 6 {
                // e.g. `5-7` means Fri, Sat, Sun (5, 6, 0).
                for v in (sa..=6).step_by(step) {
                    table[v] = true;
                    any = true;
                }
                if (7 - sa).is_multiple_of(step) {
                    table[0] = true;
                    any = true;
                }
                continue;
            }
            if sa > sb {
                return Err(format!("Cron range start > end in '{part}'"));
            }
            (sa, sb)
        } else {
            let v = parse_bound(range_str, min, max, wrap_sunday)?;
            if part.contains('/') { (v, max) } else { (v, v) }
        };

        for v in (start..=end).step_by(step) {
            if v <= max {
                table[v] = true;
                any = true;
            }
        }
    }
    if !any {
        return Err(format!("Cron field '{raw}' matches no values"));
    }
    Ok(table)
}

fn parse_bound(token: &str, min: usize, max: usize, wrap_sunday: bool) -> Result<usize, String> {
    let v = token
        .trim()
        .parse::<usize>()
        .map_err(|_| format!("Invalid cron value '{token}'"))?;
    if wrap_sunday && v == 7 {
        return Ok(0);
    }
    if v < min || v > max {
        return Err(format!("Cron value {v} out of range {min}..={max}"));
    }
    Ok(v)
}
