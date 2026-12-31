use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::board_access::site_of;
use crate::model::enums::request_state::RequestState;
use crate::model::structs::board_request::BoardRequest;
use crate::{
    AccessDecision, ApprovedGet, BoardAccess, NetworkIssue, RequestAnswer, RequestQueue,
    RequestStep,
};

/// Requests that may wait behind the current one.
const MAX_WAITING: usize = 8;
/// Questions one page may put to the user.
const MAX_QUESTIONS: u32 = 32;
/// Requests to allowed sites within `RATE_WINDOW`.
const MAX_RATE: usize = 120;
const RATE_WINDOW: Duration = Duration::from_secs(60);

/// Unique across pages, so a late answer never reaches the request of another page.
static NEXT_TOKEN: AtomicU64 = AtomicU64::new(1);

impl RequestQueue {
    /// Puts a request in line. No DNS resolution or other network activity takes place here.
    pub fn push(&mut self, id: u32, address: &str) -> Result<(), NetworkIssue> {
        let site = site_of(address).ok_or(NetworkIssue::InvalidUrl)?;
        if self.waiting.len() >= MAX_WAITING {
            return Err(NetworkIssue::TooManyRequests);
        }
        self.waiting.push_back(BoardRequest {
            id,
            address: address.to_owned(),
            site,
        });
        Ok(())
    }

    /// Takes the next request once the current one is over. The host repeats the call after a
    /// `Refuse`, until it gets another step or nothing.
    pub fn advance(&mut self, access: &BoardAccess, now: Instant) -> Option<RequestStep> {
        if self.current.is_some() {
            return None;
        }
        let request = self.waiting.pop_front()?;
        let allowed = access.permits(&request.address);
        let within_limit = if allowed {
            self.take_rate(now)
        } else {
            self.questions < MAX_QUESTIONS
        };
        if !within_limit {
            return Some(RequestStep::Refuse(request.id));
        }
        let token = NEXT_TOKEN.fetch_add(1, Ordering::Relaxed);
        if allowed {
            self.current = Some((token, RequestState::Loading(request.id)));
            return Some(RequestStep::Load {
                token,
                get: ApprovedGet(request.address),
            });
        }
        self.questions += 1;
        self.current = Some((token, RequestState::Asking(request)));
        Some(RequestStep::Ask)
    }

    fn take_rate(&mut self, now: Instant) -> bool {
        while self
            .started
            .front()
            .is_some_and(|start| now.saturating_duration_since(*start) >= RATE_WINDOW)
        {
            self.started.pop_front();
        }
        if self.started.len() >= MAX_RATE {
            return false;
        }
        self.started.push_back(now);
        true
    }

    /// The lists of sites have changed. A question about a site that needs none any more goes back to
    /// the head of the line, where `advance` takes it as any other request to an allowed site.
    pub fn reconsider(&mut self, access: &BoardAccess) -> bool {
        match self.current.take() {
            Some((_, RequestState::Asking(request))) if access.permits(&request.address) => {
                self.waiting.push_front(request);
                true
            }
            other => {
                self.current = other;
                false
            }
        }
    }

    /// The token and the address the user is asked about.
    pub fn question(&self) -> Option<(u64, &str)> {
        match &self.current {
            Some((token, RequestState::Asking(request))) => Some((*token, &request.address)),
            _ => None,
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self.current, Some((_, RequestState::Loading(_))))
    }

    /// Applies the user's decision to the question they saw. A stale token changes nothing.
    pub fn answer(
        &mut self,
        token: u64,
        decision: AccessDecision,
        access: &mut BoardAccess,
    ) -> Option<RequestAnswer> {
        let request = match self.current.take() {
            Some((current, RequestState::Asking(request))) if current == token => request,
            other => {
                self.current = other;
                return None;
            }
        };
        if decision == AccessDecision::Deny {
            let mut refused = vec![request.id];
            self.waiting.retain(|waiting| {
                let same_site = waiting.site == request.site;
                if same_site {
                    refused.push(waiting.id);
                }
                !same_site
            });
            return Some(RequestAnswer {
                refused,
                ..Default::default()
            });
        }
        self.current = Some((token, RequestState::Loading(request.id)));
        let always = decision == AccessDecision::Always;
        Some(RequestAnswer {
            new_site: (always && access.allow(&request.site)).then_some(request.site),
            approved: Some(ApprovedGet(request.address)),
            refused: Vec::new(),
        })
    }

    /// Ends the loading request and returns the page id that waits for its body.
    pub fn finish(&mut self, token: u64) -> Option<u32> {
        match self.current {
            Some((current, RequestState::Loading(id))) if current == token => {
                self.current = None;
                Some(id)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATES: &str = "https://api.example.com/v1/latest?key=dummy&base=USD";

    fn fresh() -> (RequestQueue, BoardAccess, Instant) {
        (Default::default(), Default::default(), Instant::now())
    }

    fn page(n: u32) -> String {
        format!("https://api.example.com/v1/latest?page={n}")
    }

    fn push(queue: &mut RequestQueue, id: u32, address: &str) {
        assert_eq!(queue.push(id, address), Ok(()), "{address}");
    }

    fn asks(queue: &mut RequestQueue, access: &BoardAccess, now: Instant) -> u64 {
        assert!(matches!(queue.advance(access, now), Some(RequestStep::Ask)));
        queue.question().unwrap().0
    }

    fn loads(queue: &mut RequestQueue, access: &BoardAccess, now: Instant) -> (u64, String) {
        match queue.advance(access, now) {
            Some(RequestStep::Load { token, get }) => (token, get.0),
            _ => panic!("the request had to run without a question"),
        }
    }

    #[test]
    fn always_allows_the_whole_site_and_once_only_the_shown_address() {
        let (mut queue, mut access, now) = fresh();
        push(&mut queue, 1, RATES);
        let token = asks(&mut queue, &access, now);
        let once = queue
            .answer(token, AccessDecision::Once, &mut access)
            .unwrap();
        assert_eq!(once.approved.unwrap().0, RATES);
        assert!(once.new_site.is_none() && once.refused.is_empty());
        assert!(access.own_sites().is_empty());
        assert_eq!(queue.finish(token), Some(1));

        // The very same address asks again.
        push(&mut queue, 2, RATES);
        let token = asks(&mut queue, &access, now);
        let always = queue
            .answer(token, AccessDecision::Always, &mut access)
            .unwrap();
        assert_eq!(always.approved.unwrap().0, RATES);
        assert_eq!(always.new_site.as_deref(), Some("api.example.com"));
        assert_eq!(queue.finish(token), Some(2));

        // Another path and other parameters of the site run at once, another site asks.
        push(&mut queue, 3, "https://api.example.com/status?x=1");
        push(&mut queue, 4, "https://cdn.example.com/a");
        let (token, address) = loads(&mut queue, &access, now);
        assert_eq!(address, "https://api.example.com/status?x=1");
        assert_eq!(queue.finish(token), Some(3));
        asks(&mut queue, &access, now);

        // A revoked site asks again from the next request on.
        let mut queue = RequestQueue::default();
        assert!(access.revoke("api.example.com"));
        push(&mut queue, 5, RATES);
        asks(&mut queue, &access, now);
    }

    #[test]
    fn only_the_shown_question_takes_an_answer_and_only_once() {
        let (mut queue, mut access, now) = fresh();
        push(&mut queue, 1, RATES);
        let token = asks(&mut queue, &access, now);
        assert!(
            queue
                .answer(token + 1, AccessDecision::Always, &mut access)
                .is_none()
        );
        assert_eq!(queue.finish(token), None);
        assert_eq!(queue.question(), Some((token, RATES)));
        assert!(
            queue
                .answer(token, AccessDecision::Once, &mut access)
                .is_some()
        );
        assert!(queue.is_loading() && queue.question().is_none());
        assert!(
            queue
                .answer(token, AccessDecision::Always, &mut access)
                .is_none()
        );
        assert!(access.own_sites().is_empty());
        assert_eq!(queue.finish(token + 1), None);
        assert_eq!(queue.finish(token), Some(1));
        assert_eq!(queue.finish(token), None);
    }

    #[test]
    fn always_goes_to_the_common_list_when_there_is_one() {
        let (mut queue, _, now) = fresh();
        let mut access = BoardAccess::new(Vec::new(), Some(Vec::new()));
        push(&mut queue, 1, RATES);
        let token = asks(&mut queue, &access, now);
        let answer = queue
            .answer(token, AccessDecision::Always, &mut access)
            .unwrap();
        assert_eq!(answer.new_site.as_deref(), Some("api.example.com"));
        assert_eq!(access.shared_sites().unwrap(), ["api.example.com"]);
        assert!(access.own_sites().is_empty());
        assert_eq!(queue.finish(token), Some(1));
    }

    #[test]
    fn a_question_goes_once_another_board_has_its_answer() {
        let (mut queue, _, now) = fresh();
        let mut access = BoardAccess::new(Vec::new(), Some(Vec::new()));
        push(&mut queue, 1, RATES);
        push(&mut queue, 2, "https://cdn.example.com/a");
        let token = asks(&mut queue, &access, now);

        // Another site is no answer to this question.
        assert!(access.set_shared(Some(vec!["cdn.example.com".into()])));
        assert!(!queue.reconsider(&access));
        assert_eq!(queue.question(), Some((token, RATES)));

        // This one is: the request loads first, as it stood, and the old question takes no answer.
        let common = ["cdn.example.com", "api.example.com"].map(String::from);
        assert!(access.set_shared(Some(common.to_vec())));
        assert!(queue.reconsider(&access));
        assert!(queue.question().is_none());
        let (loading, address) = loads(&mut queue, &access, now);
        assert_eq!(address, RATES);
        assert!(
            queue
                .answer(token, AccessDecision::Deny, &mut access)
                .is_none()
        );

        // What loads already is left alone, a revoked site too.
        assert!(access.revoke("api.example.com"));
        assert!(!queue.reconsider(&access));
        assert_eq!(queue.finish(loading), Some(1));
        assert_eq!(
            loads(&mut queue, &access, now).1,
            "https://cdn.example.com/a"
        );
    }

    #[test]
    fn a_question_that_goes_keeps_to_the_limit_of_a_minute() {
        let (mut queue, _, now) = fresh();
        let mut access = BoardAccess::new(vec!["api.example.com".into()], Some(Vec::new()));
        for id in 0..120 {
            push(&mut queue, id, &page(id));
            let (token, _) = loads(&mut queue, &access, now);
            assert_eq!(queue.finish(token), Some(id));
        }
        push(&mut queue, 120, "https://cdn.example.com/a");
        asks(&mut queue, &access, now);
        assert!(access.set_shared(Some(vec!["cdn.example.com".into()])));
        assert!(queue.reconsider(&access));
        assert!(matches!(
            queue.advance(&access, now),
            Some(RequestStep::Refuse(120))
        ));
        assert!(queue.advance(&access, now).is_none());
    }

    #[test]
    fn requests_run_one_at_a_time_in_order_and_the_ninth_waiting_is_refused() {
        let (mut queue, _, now) = fresh();
        let access = BoardAccess::new(vec!["api.example.com".into()], None);
        push(&mut queue, 1, &page(1));
        let (mut token, _) = loads(&mut queue, &access, now);
        for id in 2..=9 {
            push(&mut queue, id, &page(id));
            assert!(queue.advance(&access, now).is_none());
        }
        assert_eq!(
            queue.push(10, &page(10)),
            Err(NetworkIssue::TooManyRequests)
        );
        assert_eq!(
            queue.push(11, "http://example.com/"),
            Err(NetworkIssue::InvalidUrl)
        );
        for id in 1..=9 {
            assert_eq!(queue.finish(token), Some(id));
            if id < 9 {
                let (next, address) = loads(&mut queue, &access, now);
                assert_eq!(address, page(id + 1));
                token = next;
            }
        }
        assert!(queue.advance(&access, now).is_none());
        assert!(!queue.is_loading());
    }

    #[test]
    fn an_allowed_site_takes_120_requests_in_any_minute() {
        let (mut queue, _, start) = fresh();
        let access = BoardAccess::new(vec!["api.example.com".into()], None);
        for id in 0..120 {
            push(&mut queue, id, &page(id));
            let now = start + Duration::from_millis(u64::from(id) * 100);
            let (token, _) = loads(&mut queue, &access, now);
            assert_eq!(queue.finish(token), Some(id));
        }
        let refused = |queue: &mut RequestQueue, id, now| {
            push(queue, id, &page(id));
            assert!(matches!(
                queue.advance(&access, now),
                Some(RequestStep::Refuse(refused)) if refused == id
            ));
        };
        refused(&mut queue, 120, start + Duration::from_secs(12));
        refused(&mut queue, 121, start + Duration::from_millis(59_999));
        // The first start leaves the window after a minute, the second one 100 ms later.
        let minute = start + RATE_WINDOW;
        push(&mut queue, 122, &page(122));
        let (token, _) = loads(&mut queue, &access, minute);
        assert_eq!(queue.finish(token), Some(122));
        refused(&mut queue, 123, minute);
    }

    #[test]
    fn the_33rd_question_is_refused_and_allowed_sites_still_work() {
        let (mut queue, mut access, now) = fresh();
        for id in 1..=32 {
            push(&mut queue, id, RATES);
            let token = asks(&mut queue, &access, now);
            let answer = queue
                .answer(token, AccessDecision::Deny, &mut access)
                .unwrap();
            assert_eq!(answer.refused, [id]);
            assert!(answer.approved.is_none() && answer.new_site.is_none());
        }
        let later = now + RATE_WINDOW * 10;
        push(&mut queue, 33, RATES);
        assert!(matches!(
            queue.advance(&access, later),
            Some(RequestStep::Refuse(33))
        ));
        assert!(queue.question().is_none());
        let access = BoardAccess::new(vec!["api.example.com".into()], None);
        push(&mut queue, 34, RATES);
        loads(&mut queue, &access, later);
    }

    #[test]
    fn deny_also_drops_the_waiting_requests_to_the_same_site() {
        let (mut queue, mut access, now) = fresh();
        push(&mut queue, 1, &page(1));
        let token = asks(&mut queue, &access, now);
        push(&mut queue, 2, &page(2));
        push(&mut queue, 3, "https://cdn.example.com/a");
        push(&mut queue, 4, &page(4));
        push(&mut queue, 5, &page(5));
        let answer = queue
            .answer(token, AccessDecision::Deny, &mut access)
            .unwrap();
        assert_eq!(answer.refused, [1, 2, 4, 5]);
        asks(&mut queue, &access, now);
        assert_eq!(queue.question().unwrap().1, "https://cdn.example.com/a");
        assert!(queue.waiting.is_empty());
    }

    #[test]
    fn always_lets_the_waiting_requests_to_that_site_through() {
        let (mut queue, mut access, now) = fresh();
        push(&mut queue, 1, &page(1));
        let token = asks(&mut queue, &access, now);
        push(&mut queue, 2, &page(2));
        queue
            .answer(token, AccessDecision::Always, &mut access)
            .unwrap();
        assert!(queue.advance(&access, now).is_none());
        assert_eq!(queue.finish(token), Some(1));
        assert_eq!(loads(&mut queue, &access, now).1, page(2));
    }
}
