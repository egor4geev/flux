use crate::model::graph::QuietHours;

impl QuietHours {
    pub fn is_valid(&self) -> bool {
        self.start_hour <= 23
            && self.end_hour <= 23
            && self.start_minute <= 59
            && self.end_minute <= 59
    }

    pub fn contains(&self, hour: u8, minute: u8) -> bool {
        if !self.is_valid() {
            return false;
        }
        let now = u16::from(hour) * 60 + u16::from(minute);
        let start = u16::from(self.start_hour) * 60 + u16::from(self.start_minute);
        let end = u16::from(self.end_hour) * 60 + u16::from(self.end_minute);
        if start == end {
            return false;
        }
        if start < end {
            now >= start && now < end
        } else {
            now >= start || now < end
        }
    }

    /// Seconds until quiet hours end from the given local `(hour, minute, second)`.
    pub fn secs_until_end(&self, hour: u8, minute: u8, second: u8) -> u64 {
        let now_secs = u64::from(hour) * 3600 + u64::from(minute) * 60 + u64::from(second);
        let end_secs = u64::from(self.end_hour) * 3600 + u64::from(self.end_minute) * 60;
        if end_secs > now_secs {
            end_secs - now_secs
        } else {
            86_400 - now_secs + end_secs
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_hours_handles_overnight_and_daytime_ranges() {
        let night = QuietHours {
            start_hour: 23,
            start_minute: 0,
            end_hour: 9,
            end_minute: 0,
        };
        assert!(night.contains(23, 0));
        assert!(night.contains(2, 30));
        assert!(night.contains(8, 59));
        assert!(!night.contains(9, 0));
        assert!(!night.contains(15, 0));
        assert_eq!(night.secs_until_end(23, 30, 0), 9 * 3600 + 30 * 60);
        assert_eq!(night.secs_until_end(8, 0, 0), 3600);

        let lunch = QuietHours {
            start_hour: 13,
            start_minute: 0,
            end_hour: 14,
            end_minute: 0,
        };
        assert!(lunch.contains(13, 15));
        assert!(!lunch.contains(14, 0));
    }
}
