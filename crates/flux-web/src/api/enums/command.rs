use serde::Serialize;
use serde_json::Value;

/// Host-to-page messages, encoded as data rather than executable source.
#[derive(Debug, Serialize)]
#[serde(tag = "flux", rename_all = "snake_case")]
pub enum Command<'a> {
    Inspect {
        id: u32,
        selector: Option<&'a str>,
        x: f32,
        y: f32,
    },
    FetchResult {
        id: u32,
        body: Option<&'a str>,
    },
    Data {
        data: &'a Value,
    },
    Theme {
        dark: bool,
        colors: &'a Value,
    },
    Point {
        selector: &'a str,
    },
    Ask {
        id: &'a str,
        question: &'a str,
        choices: &'a [String],
    },
}
