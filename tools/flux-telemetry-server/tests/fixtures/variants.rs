// Included by both crates. Inspect Serde's full list so additions on either
// side fail even when the new value is missing from the fixture.
struct Variants<'a>(&'a mut Vec<&'static str>);

impl<'de> serde::Deserializer<'de> for Variants<'_> {
    type Error = serde::de::value::Error;

    fn deserialize_enum<V: serde::de::Visitor<'de>>(
        self,
        _: &'static str,
        variants: &'static [&'static str],
        _: V,
    ) -> Result<V::Value, Self::Error> {
        self.0.extend_from_slice(variants);
        Err(serde::de::Error::custom("enum inspected"))
    }
    fn deserialize_any<V: serde::de::Visitor<'de>>(self, _: V) -> Result<V::Value, Self::Error> {
        Err(serde::de::Error::custom("expected enum"))
    }
    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 char str string bytes byte_buf option
        unit unit_struct newtype_struct seq tuple tuple_struct map struct identifier ignored_any
    }
}

fn check<T: serde::de::DeserializeOwned + serde::Serialize>(
    fixture: &serde_json::Value,
    key: &str,
) -> serde_json::Result<()> {
    let mut names = vec![];
    let _ = T::deserialize(Variants(&mut names));
    names.sort_unstable();
    assert_eq!(fixture[key], serde_json::json!(names), "{key}");
    let values: Vec<T> = serde_json::from_value(fixture[key].clone())?;
    assert_eq!(serde_json::to_value(values)?, fixture[key], "{key}");
    Ok(())
}

#[test]
fn shared_wire_contract() -> serde_json::Result<()> {
    let fixture: serde_json::Value = serde_json::from_str(include_str!("wire.json"))?;
    assert_eq!(fixture["official_plugins"], serde_json::json!(IDS));
    check::<AgentProvider>(&fixture, "agent_provider")?;
    check::<Arch>(&fixture, "arch")?;
    check::<Channel>(&fixture, "channel")?;
    check::<ConcurrentAgentsMax>(&fixture, "concurrent_agents_max")?;
    check::<CpuCoresBucket>(&fixture, "cpu_cores_bucket")?;
    check::<CustomPluginsBucket>(&fixture, "custom_plugins_bucket")?;
    check::<DebugAdapterKind>(&fixture, "debug_adapter_kind")?;
    check::<DisplayScale>(&fixture, "display_scale")?;
    check::<ErrorReason>(&fixture, "error_reason")?;
    check::<EventKind>(&fixture, "event_kind")?;
    check::<EventValue>(&fixture, "event_value")?;
    check::<InstallSource>(&fixture, "install_source")?;
    check::<MonitorsBucket>(&fixture, "monitors_bucket")?;
    check::<OperatingSystem>(&fixture, "operating_system")?;
    check::<ProjectFilesBucket>(&fixture, "project_files_bucket")?;
    check::<RamBucket>(&fixture, "ram_bucket")?;
    check::<ThemeMode>(&fixture, "theme_mode")?;
    check::<TzBucket>(&fixture, "tz_bucket")?;
    check::<UiLocale>(&fixture, "ui_locale")?;
    check::<UiScaleBucket>(&fixture, "ui_scale_bucket")?;
    Ok(())
}
