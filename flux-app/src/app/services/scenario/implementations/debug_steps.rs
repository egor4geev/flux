use std::time::Duration;

use flux_dap::BreakpointAnswer;
use gpui::{AnyWindowHandle, AsyncApp, Context};

use crate::app::services::scenario::STEP_PAUSE;
use crate::editor::api::{ExecutionMark, InlineValue};
use crate::workspace::Workspace;

/// `debug-place:`, `debug-values:`, `debug-refuse:` and `debug-shift:`: what a debugging session shows in the text,
/// without a session. `None` — the step is another one.
pub(in crate::app::services::scenario) fn debug_step(
    step: &str,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Option<Duration> {
    let (kind, what) = step.split_once(':')?;
    let show = match kind {
        "debug-place" => debug_place,
        "debug-values" => debug_values,
        "debug-refuse" => debug_refuse,
        "debug-shift" => debug_shift,
        _ => return None,
    };
    let shown = window.downcast::<Workspace>().and_then(|window| {
        window
            .update(cx, |workspace, _, cx| show(workspace, what, cx))
            .ok()?
    });
    let result = if shown.is_some() { "shown" } else { "BAD STEP" };
    println!("{} -> {result}", step.to_uppercase());
    Some(STEP_PAUSE)
}

/// A line as people count them, from 0.
fn line(number: &str) -> Option<usize> {
    number.parse::<usize>().ok()?.checked_sub(1)
}

fn debug_place(workspace: &mut Workspace, what: &str, cx: &mut Context<Workspace>) -> Option<()> {
    if what == "none" {
        for editor in workspace.editors(cx) {
            editor.update(cx, |editor, cx| editor.set_execution(None, cx));
        }
        workspace.forget_answers(cx);
        return Some(());
    }
    let (what, top) = match what.strip_suffix(":caller") {
        Some(what) => (what, false),
        None => (what, true),
    };
    let (file, number) = what.rsplit_once(':')?;
    let line = line(number)?;
    let editor = workspace.editor_of(file, cx)?;
    editor.update(cx, |editor, cx| {
        editor.set_execution(Some(ExecutionMark { line, top }), cx)
    });
    Some(())
}

/// The values of the text in front: a step's words can't have spaces, `_` stands for one.
fn debug_values(workspace: &mut Workspace, what: &str, cx: &mut Context<Workspace>) -> Option<()> {
    let editor = workspace.active_editor()?;
    let mut values = Vec::new();
    for value in what.split(';').filter(|value| !value.is_empty()) {
        let (number, text) = value.split_once('=')?;
        let changed = text.ends_with('*');
        let text = text.trim_end_matches('*').replace('_', " ");
        values.push(InlineValue {
            line: line(number)?,
            text: text.into(),
            changed,
        });
    }
    editor.update(cx, |editor, cx| editor.set_inline_values(values, cx));
    Some(())
}

fn debug_refuse(workspace: &mut Workspace, what: &str, cx: &mut Context<Workspace>) -> Option<()> {
    let (number, reason) = what.split_once('=')?;
    let answer = BreakpointAnswer {
        message: Some(reason.replace('_', " ")),
        ..BreakpointAnswer::default()
    };
    workspace
        .answer_breakpoint(line(number)?, answer, cx)
        .then_some(())
}

fn debug_shift(workspace: &mut Workspace, what: &str, cx: &mut Context<Workspace>) -> Option<()> {
    let (number, taken) = what.split_once('=')?;
    let answer = BreakpointAnswer {
        verified: true,
        line: Some(line(taken)?),
        message: None,
    };
    workspace
        .answer_breakpoint(line(number)?, answer, cx)
        .then_some(())
}
