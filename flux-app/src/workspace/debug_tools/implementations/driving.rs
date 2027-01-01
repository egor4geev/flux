//! Making the program go, and waiting for where it comes.

use std::time::Instant;

use flux_dap::FrameId;
use gpui::{App, AsyncWindowContext};

use crate::agents::tools::MAX_WAIT_SECONDS;
use crate::debug::for_agents::StopReport;
use crate::debug::{Debugger, Session};
use crate::workspace::Workspace;
use crate::workspace::debug_tools::{Control, GONE, Motion, Standing, TAKEN};
use crate::workspace::run_tools::{Call, Watched};

const NOTHING: &str = "Nothing is debugged. Start with debug_launch or debug_attach.";

/// What is debugged, or was until its panel is closed.
fn session<'a>(workspace: &Workspace, cx: &'a App) -> Result<&'a Session, String> {
    let session = workspace.debug.debugger.read(cx).session();
    session.ok_or_else(|| NOTHING.into())
}

/// Reads something of the debugging; anybody may.
pub(in crate::workspace::debug_tools) fn read_session<T>(
    call: &Call,
    cx: &mut AsyncWindowContext,
    read: impl FnOnce(&Session) -> Result<T, String>,
) -> Result<T, String> {
    call.update(cx, |workspace, _, cx| read(session(workspace, cx)?))
}

/// Waits until the agent may act: while the user drives its debugging, until `end`. Somebody else's
/// is refused.
pub(in crate::workspace::debug_tools) async fn control(
    call: &Call,
    end: Instant,
    cx: &mut AsyncWindowContext,
) -> Result<Control, String> {
    let mut first = None;
    call.until(Watched::Debugger, end, cx, |workspace, late, cx| {
        let session = session(workspace, cx)?;
        if session.agent() != Some(call.caller) {
            return Err(format!(
                "This debugging was started by {}: you can only read it (debug_get_stack_trace, \
                 debug_get_scopes_and_locals, debug_get_output).",
                call.owner(session.agent())
            ));
        }
        let now = Standing {
            number: session.number(),
            at: session.stands_at(),
        };
        let before = *first.get_or_insert(now);
        match session.is_taken() && !session.is_over() {
            true if late => Err(TAKEN.into()),
            true => Ok(None),
            false if before == now => Ok(Some(Control::Yours(now))),
            false => Ok(Some(Control::Moved(now))),
        }
    })
    .await
}

/// Before another debugging of the agent takes the place of the one the user has taken over: they
/// have to give it back. Somebody else's is asked about on the card.
pub(in crate::workspace) async fn wait_for_own_control(
    call: &Call,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    let taken = call.update(cx, |workspace, _, cx| {
        let session = workspace.debug.debugger.read(cx).session();
        Ok(session.is_some_and(|session| {
            session.agent() == Some(call.caller) && session.is_taken() && !session.is_over()
        }))
    })?;
    if taken {
        control(call, call.deadline(MAX_WAIT_SECONDS), cx).await?;
    }
    Ok(())
}

/// Waits until the program stands somewhere else than at the call `previous`, or ends; when `end`
/// comes, tells how it is doing.
pub(in crate::workspace) async fn next_stop(
    call: &Call,
    number: u64,
    previous: Option<FrameId>,
    end: Instant,
    cx: &mut AsyncWindowContext,
) -> Result<String, String> {
    let report = call.until(Watched::Debugger, end, cx, |workspace, late, cx| {
        let session = workspace.debug.debugger.read(cx).session();
        let session = session.filter(|session| session.number() == number);
        let session = session.ok_or(GONE)?;
        match session.is_taken() && !session.is_over() {
            true if late => Err(TAKEN.into()),
            true => Ok(None),
            false => Ok(StopReport::of(session, previous, late)),
        }
    });
    with_code(report.await?, call, cx).await
}

async fn with_code(
    report: StopReport,
    call: &Call,
    cx: &mut AsyncWindowContext,
) -> Result<String, String> {
    let root = call.root.clone();
    let reading = cx.background_executor();
    Ok(reading.spawn(async move { report.with_code(&root) }).await)
}

/// `debug_continue_or_step`.
pub(super) async fn go(call: &Call, cx: &mut AsyncWindowContext) -> Result<String, String> {
    let motion = Motion::asked(call, cx).await?;
    let end = call.deadline(MAX_WAIT_SECONDS);
    let standing = match control(call, end, cx).await? {
        Control::Yours(standing) => standing,
        Control::Moved(standing) => {
            let now = next_stop(call, standing.number, None, end, cx).await?;
            return Ok(format!(
                "{now}\nnote: the user drove the program and gave it back. Your action wasn't \
                 done, it was meant for another place"
            ));
        }
    };
    // Paused on request or waited for, it may stand where it already does.
    let previous = match motion {
        Motion::Pause | Motion::Wait => None,
        _ => standing.at,
    };
    let moved = call.update(cx, |workspace, _, cx| {
        let debugger = workspace.debug.debugger.clone();
        debugger.update(cx, |debugger, _| {
            act(debugger, motion, standing.at.is_some())
        })
    });
    moved?;
    next_stop(call, standing.number, previous, end, cx).await
}

/// `stands` — the program can be told to go.
fn act(debugger: &mut Debugger, motion: Motion, stands: bool) -> Result<(), String> {
    let session = debugger.session().ok_or(NOTHING)?;
    if session.is_over() {
        return match motion {
            Motion::Wait => Ok(()),
            _ => Err("The program has ended. Start it again with debug_launch.".into()),
        };
    }
    if !stands && !matches!(motion, Motion::Pause | Motion::Wait) {
        return Err("The program isn't paused. Use the action wait, or pause first.".into());
    }
    match motion {
        Motion::Wait => {}
        // It stands already: the answer tells where.
        Motion::Pause if stands => {}
        Motion::Pause if session.can_pause() => debugger.pause(),
        Motion::Pause => {
            return Err(
                "The program doesn't run yet, so it can't be paused. Use the action wait.".into(),
            );
        }
        Motion::Continue => debugger.go_on(),
        Motion::Step(step) => debugger.step(step),
        Motion::RunTo(path, line) => debugger.run_to(&path, line),
    }
    Ok(())
}
