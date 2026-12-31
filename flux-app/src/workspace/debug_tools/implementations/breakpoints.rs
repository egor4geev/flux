//! The agent's breakpoints: they stand among the user's, who sees them and may change them.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use flux_dap::{BreakpointAnswer, BreakpointDetails};
use gpui::AsyncWindowContext;

use crate::agents::api::ApprovalFact;
use crate::agents::tools::MAX_WAIT_SECONDS;
use crate::debug::Session;
use crate::debug::for_agents::{is_hit_condition, runs_delve_command};
use crate::workspace::debug_tools::implementations::evaluating::code_card;
use crate::workspace::debug_tools::{NOT_AN_EXPRESSION, control};
use crate::workspace::run_tools::{Call, Watched};

/// The debugger is asked about a breakpoint for so long; what it says later is in the panel.
const TO_ANSWER: Duration = Duration::from_secs(2);

/// `debug_set_breakpoint`.
pub(super) async fn set(call: &Call, cx: &mut AsyncWindowContext) -> Result<String, String> {
    let (path, line) = call.line_of_code(cx).await?;
    let details = details(call)?;
    let (condition, message) = (details.condition.as_deref(), details.message.as_deref());
    // Only Delve stops in Go, whether anything is debugged yet or not.
    if path.extension().is_some_and(|it| it == "go") && runs_delve_command(condition, message) {
        return Err(NOT_AN_EXPRESSION.into());
    }
    let number = debugged_by_the_agent(call, cx).await?;
    let has_others = |cx: &mut AsyncWindowContext| {
        call.update(cx, |workspace, _, cx| {
            let debugger = workspace.debug.debugger.read(cx);
            Ok(debugger.has_point_of_others(call.caller, &path, line))
        })
    };
    if has_others(cx)? {
        return match details == BreakpointDetails::default() {
            true => Ok(
                "state: there is a breakpoint of somebody else already, it stays as it is. \
                        The program stops there if it has no condition"
                    .into(),
            ),
            false => Err(OTHERS.into()),
        };
    }
    // What the program will execute; a number of passes isn't.
    let code = [&details.condition, &details.message];
    let code: Vec<String> = code.into_iter().flatten().cloned().collect();
    if !code.is_empty() {
        let place = call.place_in_project(&path, line);
        let card = code_card(
            call,
            number,
            ApprovalFact::Line,
            &place,
            &place,
            code.join("\n"),
        );
        call.approve(card, cx).await?;
        if debugged_by_the_agent(call, cx).await? != number {
            return Err(
                "Another debugging has begun since the user was asked: the breakpoint \
                        wasn't set. Try once more."
                    .into(),
            );
        }
    }
    let id = call.update(cx, |workspace, _, cx| {
        if !code.is_empty() {
            call.check_chat(workspace, cx)?;
        }
        workspace.debug.debugger.update(cx, |debugger, cx| {
            let id = debugger.set_agent_point(call.caller, &path, line, details, cx);
            id.ok_or_else(|| OTHERS.to_string())
        })
    })?;
    if number.is_none() {
        return Ok(format!(
            "state: set\nline: {}\nnote: nothing is debugged yet, the debugger will check the line \
             when debug_launch starts",
            line + 1
        ));
    }
    let end = Instant::now() + TO_ANSWER;
    let answer = call.until(Watched::Debugger, end, cx, |workspace, late, cx| {
        let answer = workspace.debug.debugger.read(cx).answer(id);
        Ok(match answer {
            Some(answer) => Some(Some(answer.clone())),
            None => late.then_some(None),
        })
    });
    Ok(answer_words(answer.await?, line))
}

/// `debug_remove_breakpoint`.
pub(super) async fn remove(call: &Call, cx: &mut AsyncWindowContext) -> Result<String, String> {
    let given = |key: &str| call.input.get(key).is_some();
    let place = match given("path") || given("line") {
        true => Some(call.line_of_code(cx).await?),
        false => None,
    };
    debugged_by_the_agent(call, cx).await?;
    let removed = call.update(cx, |workspace, _, cx| {
        let place = place.as_ref().map(|(path, line)| (path.as_path(), *line));
        workspace.debug.debugger.update(cx, |debugger, cx| {
            Ok(debugger.remove_agent_points(call.caller, place, cx))
        })
    })?;
    match (removed, place) {
        (0, Some(_)) => {
            Err("There is no breakpoint of yours on this line. The user's stay.".into())
        }
        _ => Ok(format!("removed: {removed}")),
    }
}

const OTHERS: &str = "The line has a breakpoint of somebody else, and it stays as it is. Choose \
    another line for yours.";

/// The debugging the breakpoints are for, once the agent may change it; none — nothing is debugged,
/// or somebody else debugs: then they wait for the agent's own.
async fn debugged_by_the_agent(
    call: &Call,
    cx: &mut AsyncWindowContext,
) -> Result<Option<u64>, String> {
    let number = call.update(cx, |workspace, _, cx| {
        let session = workspace.debug.debugger.read(cx).session();
        Ok(session.filter(|it| !it.is_over()).map(Session::number))
    })?;
    if number.is_some() {
        control(call, call.deadline(MAX_WAIT_SECONDS), cx).await?;
    }
    Ok(number)
}

fn details(call: &Call) -> Result<BreakpointDetails, String> {
    let given = |key: &str| {
        let text = call.input[key].as_str().map(str::trim);
        text.filter(|text| !text.is_empty()).map(str::to_owned)
    };
    let details = BreakpointDetails {
        condition: given("condition"),
        hits: given("hit_condition"),
        message: given("log_message"),
    };
    match details.hits.as_deref().is_none_or(is_hit_condition) {
        true => Ok(details),
        false => Err(
            "hit_condition is a number, alone or after one of >=, >, <=, <, ==, = and %. \
                      Put anything else in condition."
                .into(),
        ),
    }
}

/// `line` — where it was set, from 0.
fn answer_words(answer: Option<BreakpointAnswer>, line: usize) -> String {
    let Some(answer) = answer else {
        return format!(
            "state: set\nline: {}\nverified: the debugger hasn't said yet",
            line + 1
        );
    };
    let stands = answer.line.unwrap_or(line);
    let mut text = format!(
        "state: set\nline: {}\nverified: {}",
        stands + 1,
        if answer.verified { "yes" } else { "no" }
    );
    if stands != line {
        text.push_str(&format!(
            "\nnote: line {} has no code to stop at, the debugger moved it",
            line + 1
        ));
    }
    if let Some(message) = answer.message.filter(|message| !message.is_empty()) {
        text.push_str(&format!("\nmessage: {message}"));
    }
    text
}

impl Call {
    /// The file and the line of the call, the line from 0; both must exist.
    pub(super) async fn line_of_code(
        &self,
        cx: &mut AsyncWindowContext,
    ) -> Result<(PathBuf, usize), String> {
        let line = self.input["line"].as_u64().filter(|line| *line > 0);
        let line = line.ok_or("Supply path and line; lines are counted from 1.")? as usize;
        let path = self.path(cx).await?;
        let counting = cx.background_executor().spawn({
            let path = path.clone();
            async move { std::fs::read(path).map(|text| text.split(|&byte| byte == b'\n').count()) }
        });
        let lines = counting
            .await
            .map_err(|error| format!("The file can't be read: {error}."))?;
        match line > lines {
            true => Err(format!("The file has only {lines} lines.")),
            false => Ok((path, line - 1)),
        }
    }

    /// `src/app.js:12`, as people write it.
    pub(super) fn place_in_project(&self, path: &std::path::Path, line: usize) -> String {
        let path = path.strip_prefix(&self.root).unwrap_or(path);
        format!("{}:{}", path.display(), line + 1)
    }
}
