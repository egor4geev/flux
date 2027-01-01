use std::time::{Duration, Instant};

use flux_base::membership::{CodeSent, Membership, MembershipError};

use crate::frame::model::membership::{Activation, Operation, Screen, SentCode};

/// The server sends one email in two minutes to an address.
const PAUSE: Duration = Duration::from_secs(120);

impl Activation {
    /// What to show, whether there `is_member` already.
    pub(in crate::frame::model::membership) fn screen(&self, is_member: bool) -> Screen {
        match &self.sent {
            _ if is_member && !self.renewing => Screen::Status,
            Some(_) => Screen::Code,
            None => Screen::Address,
        }
    }

    /// The address and the friend's access code for new fields. Only the step that shows them has
    /// them: a status may come before [`Self::confirmed`] drops the address it was confirmed with.
    pub(in crate::frame::model::membership) fn typed(&self, is_member: bool) -> (String, String) {
        match self.screen(is_member) {
            Screen::Status | Screen::Code => Default::default(),
            Screen::Address => (
                self.email.clone(),
                self.access_code.clone().unwrap_or_default(),
            ),
        }
    }

    /// Begins `operation` unless another one is under way: the buttons of it wait too.
    pub(in crate::frame::model::membership) fn begin(&mut self, operation: Operation) -> bool {
        if self.busy.is_some() {
            return false;
        }
        self.busy = Some(operation);
        self.failed = None;
        true
    }

    /// [`Self::begin`] with a request of a code to `email`.
    pub(in crate::frame::model::membership) fn begin_request(
        &mut self,
        email: &str,
        access_code: Option<&str>,
        now: Instant,
    ) -> bool {
        if self.wait_for(email, now).is_some() || !self.begin(Operation::Request) {
            return false;
        }
        if !self.is_address(email) {
            // The pause is that address's own.
            self.last_sent = None;
            self.wait_until = None;
        }
        self.email = email.to_string();
        self.access_code = access_code.map(str::to_string);
        true
    }

    fn is_address(&self, email: &str) -> bool {
        self.email.trim().to_lowercase() == email.trim().to_lowercase()
    }

    pub(in crate::frame::model::membership) fn requested(
        &mut self,
        result: Result<CodeSent, MembershipError>,
        now: Instant,
    ) {
        self.busy = None;
        match result {
            Ok(sent) => {
                self.sent = Some(SentCode {
                    hint: sent.email_hint,
                    again: self.sent.is_some(),
                    expires_at: now + sent.expires_in,
                });
                self.last_sent = Some(now);
                self.wait_until = None;
            }
            Err(error) => {
                if error == MembershipError::TooManyRequests {
                    // The pause is counted from the email; when it isn't what the server minds,
                    // from now.
                    let paused = self.last_sent.map(|sent| sent + PAUSE);
                    let until = paused.filter(|until| *until > now);
                    self.wait_until = Some(until.unwrap_or(now + PAUSE));
                }
                self.failed = Some((Operation::Request, error));
            }
        }
    }

    pub(in crate::frame::model::membership) fn confirmed(
        &mut self,
        result: Result<Membership, MembershipError>,
    ) {
        self.busy = None;
        match result {
            // The address goes with the rest: only its hidden form stays, in the status.
            Ok(_) => *self = Self::default(),
            Err(error) => self.failed = Some((Operation::Confirm, error)),
        }
    }

    pub(in crate::frame::model::membership) fn unlinked(
        &mut self,
        result: Result<(), MembershipError>,
    ) {
        self.busy = None;
        match result {
            Ok(()) => *self = Self::default(),
            Err(error) => self.failed = Some((Operation::Unlink, error)),
        }
    }

    /// Back to the address, which stays in its field.
    pub(in crate::frame::model::membership) fn other_address(&mut self) {
        if self.busy.is_none() {
            self.sent = None;
            self.failed = None;
        }
    }

    pub(in crate::frame::model::membership) fn renew(&mut self) {
        if self.busy.is_none() {
            self.renewing = true;
            self.failed = None;
        }
    }

    /// The status stays as it is.
    pub(in crate::frame::model::membership) fn keep_status(&mut self) {
        if self.busy.is_none() {
            *self = Self::default();
        }
    }

    /// The person corrects what was wrong.
    pub(in crate::frame::model::membership) fn edited(&mut self) -> bool {
        self.failed.take().is_some()
    }

    /// How long no email can be asked for to `email`.
    pub(in crate::frame::model::membership) fn wait_for(
        &self,
        email: &str,
        now: Instant,
    ) -> Option<Duration> {
        self.wait(now).filter(|_| self.is_address(email))
    }

    fn wait(&self, now: Instant) -> Option<Duration> {
        let left = self.wait_until?.saturating_duration_since(now);
        (!left.is_zero()).then_some(left)
    }

    /// The code that was sent no longer works.
    pub(in crate::frame::model::membership) fn expired(&self, now: Instant) -> bool {
        self.sent
            .as_ref()
            .is_some_and(|sent| sent.expires_at <= now)
    }

    /// When the interface has something new to say by itself: the countdown's next second, the end of
    /// the code's time.
    pub(in crate::frame::model::membership) fn next_tick(&self, now: Instant) -> Option<Duration> {
        if let Some(left) = self.wait(now) {
            return Some(left.min(Duration::from_secs(1)));
        }
        let left = self.sent.as_ref()?.expires_at.checked_duration_since(now)?;
        (!left.is_zero()).then_some(left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_base::membership::MemberRole;

    fn sent() -> Result<CodeSent, MembershipError> {
        Ok(CodeSent {
            email_hint: "r***r@example.com".into(),
            expires_in: Duration::from_secs(900),
        })
    }

    fn member() -> Membership {
        Membership {
            role: MemberRole::Pioneer,
            member_number: Some(26),
            in_status_bar: true,
            pro_price_rub: Some(49),
            pro_discount_after_pct: Some(50),
            email_hint: "r***r@example.com".into(),
            issued_at: "2026-12-29T18:00:00Z".into(),
        }
    }

    #[test]
    fn the_way_from_the_address_to_the_status_and_back() {
        let now = Instant::now();
        let mut way = Activation {
            email: "reader@example.com".into(),
            ..Activation::default()
        };
        assert_eq!(way.screen(false), Screen::Address);
        assert!(way.begin(Operation::Request));
        assert!(!way.begin(Operation::Confirm), "one at a time");
        way.requested(sent(), now);
        assert_eq!(way.screen(false), Screen::Code);
        assert!(way.begin(Operation::Confirm));
        way.confirmed(Ok(member()));
        assert_eq!(way.screen(true), Screen::Status);
        assert!(way.email.is_empty(), "the address isn't kept");
        way.renew();
        assert_eq!(way.screen(true), Screen::Address);
        way.keep_status();
        assert_eq!(way.screen(true), Screen::Status);
        assert!(way.begin(Operation::Unlink));
        way.unlinked(Ok(()));
        assert_eq!(way.screen(false), Screen::Address);
    }

    #[test]
    fn the_fields_get_the_address_back_only_on_the_way_to_the_status() {
        let now = Instant::now();
        let typed = |email: &str, code: &str| (email.to_string(), code.to_string());
        let mut way = Activation::default();
        assert!(way.begin_request("reader@example.com", Some("FLUX-1"), now));
        way.requested(Err(MembershipError::UnknownAddress), now);
        // Settings opened again: what was typed and what is wrong with it are both there.
        assert_eq!(way.typed(false), typed("reader@example.com", "FLUX-1"));
        assert!(way.failed.is_some());
        way.begin(Operation::Request);
        way.requested(sent(), now);
        // No field shows them beside the code from the letter.
        assert_eq!(way.typed(false), typed("", ""));
        way.begin(Operation::Confirm);
        // The status is there already, the answer isn't heard yet.
        assert_eq!(way.typed(true), typed("", ""));
        way.confirmed(Ok(member()));
        assert_eq!(way.typed(false), typed("", ""));
    }

    #[test]
    fn a_failure_keeps_the_place_and_goes_with_the_first_correction() {
        let now = Instant::now();
        let mut way = Activation::default();
        way.begin(Operation::Request);
        way.requested(Err(MembershipError::UnknownAddress), now);
        assert_eq!(way.screen(false), Screen::Address);
        assert!(way.edited() && !way.edited());
        way.begin(Operation::Request);
        way.requested(sent(), now);
        way.begin(Operation::Confirm);
        way.confirmed(Err(MembershipError::WrongCode));
        assert_eq!(way.screen(false), Screen::Code);
        // The status there is stays in sight when it can't be removed.
        way.keep_status();
        way.begin(Operation::Unlink);
        way.unlinked(Err(MembershipError::Storage));
        assert_eq!(way.screen(true), Screen::Status);
        assert!(way.failed.is_some());
    }

    #[test]
    fn the_pause_is_counted_from_the_last_email() {
        let now = Instant::now();
        let later = |seconds| now + Duration::from_secs(seconds);
        let mut way = Activation::default();
        assert!(way.begin_request("reader@example.com", None, now));
        way.requested(sent(), now);
        assert_eq!(way.wait(now), None, "nobody asked to wait yet");
        way.requested(Err(MembershipError::TooManyRequests), later(50));
        assert_eq!(way.wait(later(50)), Some(Duration::from_secs(70)));
        assert_eq!(way.next_tick(later(50)), Some(Duration::from_secs(1)));
        assert_eq!(way.wait(later(120)), None);
        // Past the pause it is the day's limit: the next try is in two minutes.
        way.requested(Err(MembershipError::TooManyRequests), later(200));
        assert_eq!(way.wait(later(200)), Some(PAUSE));
        // Another address has no pause of its own yet.
        assert!(!way.begin_request("Reader@example.com ", None, later(200)));
        assert!(way.begin_request("other@example.com", None, later(200)));
        assert_eq!(way.wait_for("other@example.com", later(200)), None);
    }

    #[test]
    fn the_code_works_for_as_long_as_the_server_said() {
        let now = Instant::now();
        let mut way = Activation::default();
        way.requested(sent(), now);
        assert!(!way.expired(now));
        assert_eq!(way.next_tick(now), Some(Duration::from_secs(900)));
        let end = now + Duration::from_secs(900);
        assert!(way.expired(end));
        assert_eq!(way.next_tick(end), None);
    }
}
