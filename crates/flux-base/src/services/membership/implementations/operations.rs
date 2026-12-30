use super::super::{Client, Pending};
use crate::membership::{CodeSent, Membership, MembershipError};
use gpui::{App, Task};

fn clear(cx: &mut App) {
    if cx.has_global::<Membership>() {
        cx.remove_global::<Membership>();
    }
}

/// Call after settings initialization. Startup only reads the local certificate.
pub fn init(cx: &mut App) {
    let client = Client::for_app(cx);
    Pending::run(
        cx,
        move || Ok(client.load()),
        |member, cx| {
            if let Some(member) = member {
                cx.set_global(member.clone());
            } else {
                clear(cx);
            }
        },
    )
    .detach();
}

pub fn current(cx: &App) -> Option<Membership> {
    cx.try_global::<Membership>().cloned()
}

pub fn request_code(
    email: String,
    access_code: Option<String>,
    cx: &App,
) -> Task<Result<CodeSent, MembershipError>> {
    let client = Client::for_app(cx);
    cx.background_executor()
        .spawn(async move { client.request(&email, access_code.as_deref()) })
}

pub fn confirm(
    email: String,
    otp: String,
    cx: &mut App,
) -> Task<Result<Membership, MembershipError>> {
    let client = Client::for_app(cx);
    Pending::run(
        cx,
        move || client.confirm(&email, &otp),
        |member, cx| cx.set_global(member.clone()),
    )
}

pub fn unlink(cx: &mut App) -> Task<Result<(), MembershipError>> {
    let client = Client::for_app(cx);
    Pending::run(cx, move || client.remove(), |(), cx| clear(cx))
}
