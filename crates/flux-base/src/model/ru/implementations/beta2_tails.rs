//! Russian translations for 0.12.0-beta.2 telemetry UI and tail fixes.

pub(super) const STRINGS: &[(&str, &str)] = &[
    ("Custom profile", "Отдельный профиль"),
    ("Scenario", "Сценарий"),
    ("Temporary path", "Временная папка"),
    (
        "Blocked by DO_NOT_TRACK=1 in the environment — nothing is sent.",
        "Отключено переменной DO_NOT_TRACK=1 в окружении — данные не отправляются.",
    ),
    (
        "Blocked by FLUX_NO_TELEMETRY=1 in the environment — nothing is sent.",
        "Отключено переменной FLUX_NO_TELEMETRY=1 в окружении — данные не отправляются.",
    ),
    (
        "Disabled for custom profiles (FLUX_PROFILE, FLUX_CONFIG_DIR, FLUX_SETTINGS_FILE, or --profile) — nothing is sent.",
        "Отключено для отдельных профилей (FLUX_PROFILE, FLUX_CONFIG_DIR, FLUX_SETTINGS_FILE или --profile) — данные не отправляются.",
    ),
    (
        "Disabled in CI environments — nothing is sent.",
        "Отключено в CI-окружении — данные не отправляются.",
    ),
    (
        "Disabled in automated scenario mode — nothing is sent.",
        "Отключено в автоматическом сценарном режиме — данные не отправляются.",
    ),
    (
        "Disabled when running from a temporary or playground folder — nothing is sent.",
        "Отключено при запуске из временной или тестовой папки — данные не отправляются.",
    ),
    (
        "Blocked by DO_NOT_TRACK=1 — outbound delivery is disabled.",
        "Отключено переменной DO_NOT_TRACK=1 — отправка заблокирована.",
    ),
    (
        "Blocked by FLUX_NO_TELEMETRY=1 — outbound delivery is disabled.",
        "Отключено переменной FLUX_NO_TELEMETRY=1 — отправка заблокирована.",
    ),
    (
        "Custom profile — outbound delivery is blocked.",
        "Отдельный профиль — отправка заблокирована.",
    ),
    (
        "CI environment — outbound delivery is blocked.",
        "CI-окружение — отправка заблокирована.",
    ),
    (
        "Automated scenario mode — outbound delivery is blocked.",
        "Автоматический сценарный режим — отправка заблокирована.",
    ),
    (
        "Temporary or playground path — outbound delivery is blocked.",
        "Временная или тестовая папка — отправка заблокирована.",
    ),
    ("Sent on {0} at {1} · {2}", "Отправлено {0} в {1} · {2}"),
    ("Usage sharing is turned off", "Сбор данных отключён"),
    (
        "Nothing is queued or sent while usage sharing is disabled. Turn on “Share data with Flux” in Settings to send anonymous counters.",
        "Пока сбор данных выключен, пакеты не накапливаются и не отправляются. Включите «Делиться данными с Flux» в настройках, чтобы отправлять анонимные счётчики.",
    ),
];
pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
