use super::super::{BlockReason, Channel};
use std::{env, path::Path, sync::OnceLock};

pub(super) fn channel() -> Channel {
    if option_env!("FLUX_BUILD_CHANNEL") == Some("beta") {
        Channel::Beta
    } else {
        Channel::Stable
    }
}

pub(super) fn release() -> Option<String> {
    if cfg!(any(test, debug_assertions, feature = "scenario"))
        || !matches!(option_env!("FLUX_BUILD_CHANNEL"), Some("beta" | "stable"))
    {
        return None;
    }
    let url = option_env!("FLUX_TELEMETRY_RELEASE_URL")?;
    endpoint(url).filter(|s| s.starts_with("https://"))
}

fn endpoint(value: &str) -> Option<String> {
    if let Some(host) = value.strip_prefix("https://") {
        let host = host.strip_suffix("/v1/events")?;
        return (host.len() <= 253
            && host.split('.').all(|label| {
                !label.is_empty()
                    && label.len() <= 63
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            }))
        .then(|| value.to_owned());
    }
    let addr = value.strip_prefix("http://")?.trim_end_matches('/');
    let (host, port) = addr
        .strip_suffix("/v1/events")
        .unwrap_or(addr)
        .rsplit_once(':')?;
    let host = match host {
        "localhost" | "127.0.0.1" => "127.0.0.1",
        "[::1]" => "[::1]",
        _ => return None,
    };
    let port = port.parse::<std::num::NonZeroU16>().ok()?;
    Some(format!("http://{host}:{port}/v1/events"))
}

fn temporary(path: &Path, executable: bool) -> bool {
    let s = format!(
        "{}/",
        path.to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase()
    );
    let folders = s.starts_with("/var/folders/") || s.starts_with("/private/var/folders/");
    s.starts_with("/tmp/")
        || s.starts_with("/private/tmp/")
        || (folders && !(executable && s.contains("/apptranslocation/")))
        || s.contains("/playground/")
        || s.contains("/temp/")
        || (cfg!(windows)
            && env::var_os("TEMP").is_some_and(|p| {
                !p.is_empty()
                    && s.starts_with(&format!(
                        "{}/",
                        p.to_string_lossy()
                            .replace('\\', "/")
                            .trim_end_matches('/')
                            .to_ascii_lowercase()
                    ))
            }))
}

fn check(
    get: impl Fn(&str) -> String,
    profile: bool,
    temp: bool,
    local: bool,
) -> Result<(), BlockReason> {
    use BlockReason::*;
    let any = |names: &[&str]| names.iter().any(|n| !get(n).is_empty());
    if get("DO_NOT_TRACK") == "1" {
        Err(DoNotTrack)
    } else if get("FLUX_NO_TELEMETRY") == "1" {
        Err(NoTelemetryEnv)
    } else if local {
        Ok(())
    } else if any(&[
        "CI",
        "GITHUB_ACTIONS",
        "GITHUB_RUN_ID",
        "GITLAB_CI",
        "BUILDKITE",
        "JENKINS_URL",
    ]) {
        Err(CiEnv)
    } else if any(&["FLUX_SCENARIO", "FLUX_SCENARIO_HEADLESS"]) {
        Err(ScenarioMode)
    } else if profile || any(&["FLUX_PROFILE", "FLUX_CONFIG_DIR", "FLUX_SETTINGS_FILE"]) {
        Err(CustomProfile)
    } else if temp {
        Err(TempOrPlaygroundPath)
    } else {
        Ok(())
    }
}

pub(super) fn target(path: Option<&Path>) -> Result<String, BlockReason> {
    static TEMP: OnceLock<bool> = OnceLock::new();
    let local = env::var("FLUX_TELEMETRY_URL")
        .ok()
        .filter(|v| v.starts_with("http://"))
        .and_then(|v| endpoint(&v));
    let temp = *TEMP.get_or_init(|| env::current_exe().map_or(true, |p| temporary(&p, true)))
        || path.is_some_and(|p| temporary(p, false));
    check(
        |n| {
            env::var_os(n)
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        },
        env::args_os().any(|a| a == "--profile" || a.to_string_lossy().starts_with("--profile=")),
        temp,
        local.is_some(),
    )?;
    if local.is_none() && cfg!(feature = "scenario") {
        return Err(BlockReason::ScenarioMode);
    }
    local.or_else(release).ok_or(if cfg!(debug_assertions) {
        BlockReason::DebugBuild
    } else {
        BlockReason::NoReleaseUrl
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guards() {
        use BlockReason::*;
        assert!(release().is_none());
        for (keys, reason) in [
            (
                "CI GITHUB_ACTIONS GITHUB_RUN_ID GITLAB_CI BUILDKITE JENKINS_URL",
                CiEnv,
            ),
            ("DO_NOT_TRACK", DoNotTrack),
            ("FLUX_NO_TELEMETRY", NoTelemetryEnv),
            (
                "FLUX_PROFILE FLUX_CONFIG_DIR FLUX_SETTINGS_FILE",
                CustomProfile,
            ),
            ("FLUX_SCENARIO FLUX_SCENARIO_HEADLESS", ScenarioMode),
        ] {
            for key in keys.split_whitespace() {
                let get = |k: &str| if k == key { "1".into() } else { String::new() };
                assert_eq!(check(get, false, false, false), Err(reason));
                assert_eq!(
                    check(get, true, true, true).is_err(),
                    matches!(reason, DoNotTrack | NoTelemetryEnv)
                );
            }
        }
        assert_eq!(
            check(|_| String::new(), true, false, false),
            Err(CustomProfile)
        );
        for s in [
            "/tmp/x",
            "/private/tmp/x",
            "/var/folders/x",
            "/a/playground/x",
            r"C:\Temp\x",
        ] {
            assert!(temporary(Path::new(s), true))
        }
    }
    #[test]
    fn endpoints() {
        for good in [
            "http://[::1]:99",
            "http://localhost:80/",
            "http://127.0.0.1:42/v1/events",
            "https://example.org/v1/events",
        ] {
            assert!(endpoint(good).is_some())
        }
        for bad in [
            "http://example.org/v1/events",
            "http://localhost:1@evil",
            "https://a@b/v1/events",
            "https://a/v1/events?q",
            "https://a/v1/events#",
            "https://a/",
            "http://127.0.0.1:0",
        ] {
            assert!(endpoint(bad).is_none())
        }
    }
    #[test]
    fn quarantined_app_is_not_a_temporary_install() {
        let path = Path::new(
            "/private/var/folders/ab/cd/T/AppTranslocation/UUID/d/Flux.app/Contents/MacOS/flux",
        );
        assert!(!temporary(path, true));
        assert!(temporary(path, false));
        assert!(temporary(
            Path::new("/private/var/folders/ab/cd/T/Flux.app/Contents/MacOS/flux"),
            true
        ));
        assert!(temporary(Path::new("/tmp/AppTranslocation/Flux"), true));
    }
}
