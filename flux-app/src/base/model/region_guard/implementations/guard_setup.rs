//! Starting the guard, checking again, and the countries scenarios pretend.

use std::sync::Mutex;

use flux_agent::region::{self, Location};
use gpui::{App, AppContext as _, Context, Entity, actions};

use crate::base::model::region_guard::{GlobalGuard, RegionGuard};
use crate::workspace::Workspace;

actions!(
    region,
    [
        /// Asks the country again (the flag's popover, the banners, a notification).
        CheckCountry
    ]
);

/// The guard of the app, once [`init`] has run.
pub fn global(cx: &App) -> Option<Entity<RegionGuard>> {
    cx.try_global::<GlobalGuard>()
        .map(|global| global.0.clone())
}

pub fn init(cx: &mut App) {
    let guard = cx.new(RegionGuard::new);
    cx.set_global(GlobalGuard(guard.clone()));
    cx.on_action(|_: &CheckCountry, cx| check_again(cx));
    cx.observe_new(move |_: &mut Workspace, _, cx: &mut Context<Workspace>| {
        cx.observe(&guard, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&guard, |workspace, _, event, cx| {
            crate::agents::region_status::on_event(workspace, event, cx)
        })
        .detach();
    })
    .detach();
}

/// "Check Again": refreshes every active route (resetting any currently blocked route to Checking).
pub fn check_again(cx: &mut App) {
    if let Some(guard) = global(cx) {
        guard.update(cx, |guard, cx| guard.check_all(false, cx));
    }
}

/// The `region:<code>` step of a scenario: overrides all routes' detected country and checks now.
#[cfg(feature = "scenario")]
pub fn simulate(code: &str, cx: &mut App) {
    *OVERRIDE.lock().unwrap_or_else(|err| err.into_inner()) = Some(code.to_string());
    if let Some(guard) = global(cx) {
        guard.update(cx, |guard, cx| guard.check_all(true, cx));
    }
}

/// The country set by a scenario's `region:` step.
pub(in crate::base::model::region_guard) static OVERRIDE: Mutex<Option<String>> = Mutex::new(None);

pub(in crate::base::model::region_guard) fn pretend(text: &str) -> Result<Location, String> {
    let mut words = text.split_whitespace();
    let country = words
        .next()
        .and_then(region::normalize)
        .ok_or_else(|| format!("no country in {text:?}"))?;
    Ok(Location {
        country,
        ip: words.next().map(str::to_string),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenarios_pretend_a_country() {
        assert_eq!(
            pretend("ru 203.0.113.7\n"),
            Ok(Location {
                country: "RU".into(),
                ip: Some("203.0.113.7".into()),
            })
        );
        assert_eq!(
            pretend("FI"),
            Ok(Location {
                country: "FI".into(),
                ip: None,
            })
        );
        assert!(pretend("fail").is_err());
        assert!(pretend("").is_err());
    }
}
