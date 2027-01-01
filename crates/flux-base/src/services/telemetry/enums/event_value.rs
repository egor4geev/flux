/// Closed enum of bucketed scalar values attached to telemetry v2 events.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum EventValue {
    // Session duration
    #[serde(rename = "<1m")]
    SessionLt1m,
    #[serde(rename = "1-5m")]
    Session1To5m,
    #[serde(rename = "5-20m")]
    Session5To20m,
    #[serde(rename = "20-60m")]
    Session20To60m,
    #[serde(rename = "1-3h")]
    Session1To3h,
    #[serde(rename = ">3h")]
    SessionGt3h,

    // Startup latency
    #[serde(rename = "<300ms")]
    StartupLt300ms,
    #[serde(rename = "300-700ms")]
    Startup300To700ms,
    #[serde(rename = "700ms-1.5s")]
    Startup700msTo1500ms,
    #[serde(rename = "1.5-3s")]
    Startup1500msTo3s,
    #[serde(rename = ">3s")]
    StartupGt3s,

    // Peak RAM
    #[serde(rename = "<250mb")]
    RamLt250mb,
    #[serde(rename = "250-500mb")]
    Ram250To500mb,
    #[serde(rename = "500mb-1gb")]
    Ram500mbTo1gb,
    #[serde(rename = "1-2gb")]
    Ram1To2gb,
    #[serde(rename = ">2gb")]
    RamGt2gb,

    // Run / Test / Debug duration
    #[serde(rename = "<1s")]
    RunLt1s,
    #[serde(rename = "1-5s")]
    Run1To5s,
    #[serde(rename = "5-30s")]
    Run5To30s,
    #[serde(rename = "30s-2m")]
    Run30sTo2m,
    #[serde(rename = ">2m")]
    RunGt2m,
}
