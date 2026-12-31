use serde_json::Value;
pub(crate) struct Packet {
    pub(crate) peer: u64,
    pub(crate) message: Option<Value>,
}
