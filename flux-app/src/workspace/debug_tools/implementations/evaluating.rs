//! An expression of the agent in the program: it runs code there, so the user is asked.

use flux_dap::{FrameId, Variable};
use gpui::AsyncWindowContext;

use crate::agents::api::{ApprovalFact, ApprovalGrant, GrantScope, ToolApproval};
use crate::agents::tools::{MAX_ANSWER_BYTES, MAX_WAIT_SECONDS};
use crate::debug::Session;
use crate::debug::for_agents::ValueTree;
use crate::workspace::debug_tools::implementations::values::{check_place, depth, fill};
use crate::workspace::debug_tools::{Control, MOVED, NOT_AN_EXPRESSION, control, read_session};
use crate::workspace::run_tools::Call;

/// The longest expression.
const MAX_CHARS: usize = 4096;

/// The card has this much of the expression as its subject: whole it is below.
const SUBJECT_CHARS: usize = 60;

const SLOW: &str = "The program is still working on the expression, and the call can't wait any \
    longer. debug_get_output has the value once it is there; don't evaluate it again before that.";

/// For the lines around the value.
const ROOM_FOR_WORDS: usize = 256;

/// `debug_evaluate`.
pub(super) async fn evaluate(call: &Call, cx: &mut AsyncWindowContext) -> Result<String, String> {
    let expression = call.input["expression"].as_str().unwrap_or_default().trim();
    if expression.is_empty() || expression.chars().count() > MAX_CHARS {
        return Err(format!(
            "Supply expression, up to {MAX_CHARS} characters long."
        ));
    }
    if let Control::Moved(_) = control(call, call.deadline(MAX_WAIT_SECONDS), cx).await? {
        return Err(MOVED.into());
    }
    let (number, frame, place) = read_session(call, cx, |session| {
        let frame = session.call_to_read(call.input["frame_id"].as_u64())?;
        if session.takes_for_command(expression) {
            return Err(NOT_AN_EXPRESSION.into());
        }
        Ok((session.number(), frame, call_words(call, session, frame)))
    })?;
    let subject: String = expression.chars().take(SUBJECT_CHARS).collect();
    let card = code_card(
        call,
        Some(number),
        ApprovalFact::Frame,
        &subject,
        &place,
        expression.into(),
    );
    call.approve(card, cx).await?;
    // The user may have taken it over while they thought.
    control(call, call.deadline(MAX_WAIT_SECONDS), cx).await?;
    check_place(call, number, frame, cx)?;
    let answer = call.update(cx, |workspace, _, cx| {
        call.check_chat(workspace, cx)?;
        workspace.debug.debugger.update(cx, |debugger, cx| {
            debugger.evaluate_for_agent(frame, expression, cx)
        })
    })?;
    let executor = cx.background_executor().clone();
    let reading = async {
        let value = answer
            .await
            .map_err(|_| MOVED)?
            .map_err(|error| format!("The debugger refused the expression: {error}"))?;
        let mut tree = ValueTree::new(MAX_ANSWER_BYTES);
        let value = Variable {
            name: "value".into(),
            value: value.value,
            type_name: value.type_name,
            children: value.children,
            indexed: value.indexed,
            expression: None,
            lazy: false,
            internal: false,
        };
        tree.write(value, "", depth(call));
        fill(call, &mut tree, cx).await?;
        Ok::<_, String>(tree)
    };
    let tree = call.in_time(reading, &executor).await.ok_or(SLOW)??;
    let mut text = format!("frame_id: {}\n\n{}", frame.0, tree.text());
    // To read on would be to evaluate it once more.
    if text.len() > MAX_ANSWER_BYTES - ROOM_FOR_WORDS {
        text.truncate(text.floor_char_boundary(MAX_ANSWER_BYTES - ROOM_FOR_WORDS));
        text.push_str("\n[cut here: evaluate a part of it to see more]");
    }
    Ok(text)
}

/// `code` runs in the program when the user agrees; for the rest of the debugging `number` too, if
/// they say so.
pub(super) fn code_card(
    call: &Call,
    number: Option<u64>,
    fact: ApprovalFact,
    subject: &str,
    place: &str,
    code: String,
) -> ToolApproval {
    ToolApproval {
        tool: call.tool.clone(),
        subject: subject.into(),
        code,
        facts: vec![(fact, place.into())],
        grant: number.map(|number| ApprovalGrant {
            scope: GrantScope::Debugging,
            key: format!("debugging:{number}"),
        }),
    }
}

/// `total — src/orders.js:14`.
fn call_words(call: &Call, session: &Session, frame: FrameId) -> String {
    let threads = session.state().threads().iter();
    let mut calls = threads.flat_map(|thread| session.state().frames(thread.id));
    let Some(found) = calls.find(|found| found.id == frame) else {
        return String::new();
    };
    match &found.place {
        Some(place) => {
            let place = call.place_in_project(&place.path, place.line);
            format!("{} — {place}", found.name)
        }
        None => found.name.clone(),
    }
}
