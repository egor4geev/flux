use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum RequestError {
    /// The server answered with an error (`code`, `message`, its `data`); `ContentModified` and
    /// `RequestCancelled` included.
    Server {
        code: i64,
        message: String,
        data: Option<Value>,
    },
    /// The server is gone.
    Exited,
    /// The response didn't fit the request's result type.
    Decode(String),
    /// Not initialized yet.
    NotReady,
}
