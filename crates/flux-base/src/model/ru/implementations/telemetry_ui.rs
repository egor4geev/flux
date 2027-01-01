//! Russian translations for Settings → System transparent telemetry UI (0.12.0-beta.1).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // Settings → System: Usage data section
    ("Usage data", "Данные об использовании"),
    ("Enabled", "Включено"),
    ("Enabled · {0}", "Включено · {0}"),
    ("Dev / Anti-Junk", "Локальная сборка"),
    (
        "Only anonymous counters and coarse system specs — no code, prompts, paths or IP.",
        "Только анонимные счётчики и общие параметры системы — без кода, промптов, путей и IP.",
    ),
    (
        "telemetry privacy analytics usage",
        "телеметрия приватность аналитика использование данные",
    ),
    (
        "Disabled in local, CI, and test builds — nothing is sent.",
        "Отключено в локальных, CI- и тестовых сборках — данные наружу не отправляются.",
    ),
    (
        "Outbound delivery is disabled in local, CI, and scenario builds.",
        "Отправка наружу отключена в локальных, CI- и сценарных сборках.",
    ),
    ("No code or prompts", "Без кода и промптов"),
    ("No paths", "Без путей"),
    ("No IP address", "Без IP-адреса"),
    ("Installation ID", "ID установки"),
    (
        "Anonymous random profile ID",
        "Анонимный случайный ID профиля",
    ),
    (
        "telemetry id exclude analytics",
        "телеметрия id исключить аналитика статистика",
    ),
    (
        "Anonymous random profile ID. Copy it to exclude your machine on the stats server.",
        "Случайный анонимный ID этого профиля. Скопируйте, чтобы исключить свою машину на сервере статистики.",
    ),
    (
        "Copy short installation ID to exclude this machine on the stats server",
        "Скопировать короткий ID установки, чтобы исключить эту машину на сервере статистики",
    ),
    ("Reset installation ID", "Сбросить ID установки"),
    ("Last sent payload", "Последний отправленный пакет"),
    ("View last JSON", "Посмотреть последний JSON"),
    (
        "Inspect the last sent telemetry payload",
        "Просмотреть последний отправленный пакет телеметрии",
    ),
    (
        "telemetry json privacy payload",
        "телеметрия json приватность пакет",
    ),
    (
        "Local or test build — outbound delivery is blocked.",
        "Локальная или тестовая сборка — отправка заблокирована.",
    ),
    (
        "Usage sharing is turned off — nothing is queued or sent.",
        "Сбор данных отключён — ничего не накапливается и не отправляется.",
    ),
    ("Sent at {0} · {1}", "Отправлено в {0} · {1}"),
    ("Last payload saved · {0}", "Последний пакет сохранён · {0}"),
    ("Nothing has been sent yet.", "Ещё ничего не отправлялось."),
    // Modal: Last sent JSON
    ("Last sent JSON", "Последний отправленный JSON"),
    ("Copy JSON", "Скопировать JSON"),
    ("Nothing has been sent yet", "Ещё ничего не отправлялось"),
    (
        "Batches are flushed every 2 minutes during active use. Once the first anonymous payload is sent, its full JSON appears here.",
        "Пакеты отправляются раз в 2 минуты при активной работе. Как только первый анонимный пакет уйдёт, его полный JSON появится здесь.",
    ),
    (
        "This exact payload was sent to the telemetry endpoint. Every field is a typed enum or coarse bucket — no source code, prompts, paths or IP addresses.",
        "Ровно этот пакет был отправлен на сервер телеметрии. Все поля строго типизированы — без исходного кода, промптов, путей и IP-адресов.",
    ),
    (
        "Blocked by Anti-Junk guard",
        "Отправка отключена защитой Anti-Junk",
    ),
    (
        "Running a local debug build (debug_assertions). Telemetry never leaves your machine in development builds.",
        "Запущена локальная отладочная сборка (debug_assertions). В сборках разработчика телеметрия никогда не покидает компьютер.",
    ),
    (
        "Running in automated UI scenario mode. Outbound telemetry is always blocked in tests and scenarios.",
        "Запущен автоматический режим UI-сценариев. В тестах и сценариях отправка телеметрии всегда заблокирована.",
    ),
    (
        "Detected a CI environment variable. Outbound telemetry is automatically disabled on CI runners.",
        "Обнаружена переменная среды CI. На CI-раннерах отправка телеметрии отключается автоматически.",
    ),
    (
        "Detected DO_NOT_TRACK=1 in the environment. Flux respects this signal and blocks telemetry.",
        "Обнаружен флаг DO_NOT_TRACK=1 в окружении. Flux уважает этот сигнал и блокирует телеметрию.",
    ),
    (
        "Detected FLUX_NO_TELEMETRY in the environment. Outbound telemetry is disabled.",
        "Обнаружена переменная FLUX_NO_TELEMETRY в окружении. Отправка телеметрии отключена.",
    ),
    (
        "Running with a custom profile (FLUX_PROFILE, FLUX_CONFIG_DIR, FLUX_SETTINGS_FILE, or --profile). Outbound telemetry is blocked for isolated profiles.",
        "Запущено с отдельным профилем (FLUX_PROFILE, FLUX_CONFIG_DIR, FLUX_SETTINGS_FILE или --profile). Для изолированных профилей отправка телеметрии заблокирована.",
    ),
    (
        "Running from a temporary or playground path. Outbound telemetry is blocked outside standard installs.",
        "Запущено из временной или тестовой папки. Вне стандартной установки отправка телеметрии заблокирована.",
    ),
    (
        "This build has no release telemetry endpoint compiled in. Outbound delivery is disabled by Anti-Junk.",
        "В этой сборке не задан релизный адрес телеметрии. Отправка наружу отключена защитой Anti-Junk.",
    ),
];
pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
