//! What only reads the debugging, and its end. The user's may be read too.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use flux_dap::ThreadId;
use gpui::AsyncWindowContext;

use crate::agents::tools::{AnswerPage, MAX_ANSWER_BYTES, MAX_WAIT_SECONDS};
use crate::debug::Session;
use crate::debug::for_agents::{missing_calls, stack_text, state_words};
use crate::workspace::debug_tools::implementations::{breakpoints, driving, evaluating, values};
use crate::workspace::debug_tools::{GONE, control, read_session};
use crate::workspace::run_tools::{Call, Watched};

/// The debugger is asked for the calls of a thread for so long; then the answer has those it gave.
const TO_ANSWER: Duration = Duration::from_secs(5);

/// The longest a value is waited for.
const TO_READ: Duration = Duration::from_secs(MAX_WAIT_SECONDS);

/// A tool that debugs, except for those that start a debugging.
pub(in crate::workspace) async fn answer(
    call: &Call,
    cx: &mut AsyncWindowContext,
) -> Result<String, String> {
    match call.tool.as_str() {
        "debug_continue_or_step" => driving::go(call, cx).await,
        "debug_set_breakpoint" => breakpoints::set(call, cx).await,
        "debug_remove_breakpoint" => breakpoints::remove(call, cx).await,
        "debug_get_stack_trace" => stack(call, cx).await,
        "debug_get_scopes_and_locals" => values::variables(call, TO_READ, cx).await,
        "debug_evaluate" => evaluating::evaluate(call, cx).await,
        "debug_get_output" => output(call, cx),
        "debug_stop" => stop(call, cx).await,
        tool => Err(format!("Flux has no tool {tool}.")),
    }
}

/// `debug_get_stack_trace`.
async fn stack(call: &Call, cx: &mut AsyncWindowContext) -> Result<String, String> {
    let thread = call.input["thread_id"].as_u64().map(ThreadId);
    let offset = call.offset().unwrap_or(0);
    let enough = offset.saturating_add(MAX_ANSWER_BYTES);
    read_session(call, cx, |session| stack_text(session, thread))?;
    let mut asked = HashSet::new();
    let end = Instant::now() + TO_ANSWER;
    call.until(Watched::Debugger, end, cx, |workspace, late, cx| {
        let debugger = workspace.debug.debugger.read(cx);
        let session = debugger.session().ok_or(GONE)?;
        let missing = missing_calls(session, thread, enough);
        if let Some((thread, from)) = missing.filter(|_| !late) {
            if asked.insert((thread, from)) {
                debugger.ask_for_calls(thread, from);
            }
            return Ok(None);
        }
        let page = AnswerPage {
            head: &head(session),
            text: &flux_run::clean(&stack_text(session, thread)?, false),
            offset: Some(offset),
            ..AnswerPage::default()
        };
        Ok(Some(page.write()))
    })
    .await
}

/// `debug_get_output`.
fn output(call: &Call, cx: &mut AsyncWindowContext) -> Result<String, String> {
    read_session(call, cx, |session| {
        let printed = session.console().printed();
        let page = AnswerPage {
            head: &head(session),
            text: &printed.text,
            gone: printed.gone,
            offset: call.offset(),
            goes_on: !session.is_over(),
        };
        Ok(page.write())
    })
}

/// `debug_stop`: at any time, a build too.
async fn stop(call: &Call, cx: &mut AsyncWindowContext) -> Result<String, String> {
    control(call, call.deadline(MAX_WAIT_SECONDS), cx).await?;
    let attached = read_session(call, cx, |session| {
        Ok(session.is_attached() && !session.is_over())
    })?;
    call.update(cx, |workspace, _, cx| {
        let debugger = &workspace.debug.debugger;
        debugger.update(cx, |debugger, cx| debugger.close(cx));
        Ok(match attached {
            true => "state: detached. The program goes on; your breakpoints are gone",
            false => "state: stopped. The program and your breakpoints are gone",
        }
        .into())
    })
}

fn head(session: &Session) -> String {
    format!(
        "debug_id: {}\nstate: {}",
        session.number(),
        state_words(session.status())
    )
}
