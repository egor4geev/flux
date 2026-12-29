use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EventValue {
    #[serde(rename = "<1m")]
    DurationLess1m,
    #[serde(rename = "1-5m")]
    Duration1To5m,
    #[serde(rename = "5-20m")]
    Duration5To20m,
    #[serde(rename = "20-60m")]
    Duration20To60m,
    #[serde(rename = "1-3h")]
    Duration1To3h,
    #[serde(rename = ">3h")]
    DurationOver3h,
    #[serde(rename = "<300ms")]
    DurationLess300ms,
    #[serde(rename = "300-700ms")]
    Duration300To700ms,
    #[serde(rename = "700ms-1.5s")]
    Startup700To1500ms,
    #[serde(rename = "1.5-3s")]
    Startup1500To3000ms,
    #[serde(rename = ">3s")]
    DurationOver3s,
    #[serde(rename = "<250mb")]
    PeakRamLess250mb,
    #[serde(rename = "250-500mb")]
    PeakRam250To500mb,
    #[serde(rename = "500mb-1gb")]
    PeakRam500mbTo1gb,
    #[serde(rename = "1-2gb")]
    PeakRam1To2gb,
    #[serde(rename = ">2gb")]
    PeakRamOver2gb,
    #[serde(rename = "<1s")]
    DurationLess1s,
    #[serde(rename = "1-5s")]
    Duration1To5s,
    #[serde(rename = "5-30s")]
    Duration5To30s,
    #[serde(rename = "30s-2m")]
    Duration30sTo2m,
    #[serde(rename = ">2m")]
    DurationOver2m,
}
