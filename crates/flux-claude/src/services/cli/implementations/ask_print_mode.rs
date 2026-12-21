//! [`Cli::ask`]'s print mode: its arguments and its answer.
//!
//! [`Cli::ask`]: crate::Cli::ask

use serde_json::Value;

/// The arguments of [`Cli::ask`]: print mode with the result as JSON, no tools, no MCP servers
/// of the user's configuration, no transcript.
pub(in crate::services::cli) fn ask_args(model: Option<&str>) -> Vec<String> {
    let mut args: Vec<String> = [
        "-p",
        "--output-format",
        "json",
        "--no-session-persistence",
        "--tools=",
        "--strict-mcp-config",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    if let Some(model) = model {
        args.push(format!("--model={model}"));
    }
    args
}

/// The answer in the CLI's JSON result (`{"type":"result","is_error":false,"result":"…"}`), or
/// the error it reports, or the last line of its stderr.
pub(in crate::services::cli) fn ask_answer(
    stdout: &str,
    stderr: &str,
    code: Option<i32>,
) -> Result<String, String> {
    let result = stdout
        .lines()
        .rev()
        .filter_map(|line| serde_json::from_str::<Value>(line.trim()).ok())
        .find(|value| value["type"] == "result");
    match result {
        Some(result) if result["is_error"] != true => match result["result"].as_str() {
            Some(text) if !text.trim().is_empty() => Ok(text.trim().to_string()),
            _ => Err("Claude gave an empty answer.".to_string()),
        },
        Some(result) => Err(result["result"]
            .as_str()
            .filter(|text| !text.trim().is_empty())
            .map(|text| text.trim().to_string())
            .or_else(|| {
                result["errors"]
                    .as_array()
                    .and_then(|errors| errors.first())
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_else(|| "Claude couldn't answer.".to_string())),
        None => Err(stderr
            .lines()
            .rev()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| match code {
                Some(code) => format!("claude exited with code {code}."),
                None => "claude was stopped.".to_string(),
            })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_without_a_session() {
        assert_eq!(
            ask_args(Some("haiku")),
            [
                "-p",
                "--output-format",
                "json",
                "--no-session-persistence",
                "--tools=",
                "--strict-mcp-config",
                "--model=haiku",
            ]
        );
        assert!(!ask_args(None).iter().any(|arg| arg.starts_with("--model")));

        let ok = r#"{"type":"result","subtype":"success","is_error":false,"result":"  Fix the parser\n"}"#;
        assert_eq!(
            ask_answer(ok, "", Some(0)),
            Ok("Fix the parser".to_string())
        );
        let failed = r#"{"type":"result","subtype":"success","is_error":true,"result":"Not logged in · Please run /login"}"#;
        assert_eq!(
            ask_answer(failed, "", Some(1)),
            Err("Not logged in · Please run /login".to_string())
        );
        assert_eq!(
            ask_answer(
                "",
                "warming up\nerror: unknown option '--tools='\n",
                Some(1)
            ),
            Err("error: unknown option '--tools='".to_string())
        );
        assert_eq!(
            ask_answer("", "", Some(2)),
            Err("claude exited with code 2.".to_string())
        );
    }
}
