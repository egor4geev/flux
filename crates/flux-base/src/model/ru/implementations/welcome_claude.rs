//! The welcome guide's Claude Code slide and "All set" (part 10.7).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // Claude Code.
    ("Waiting for the sign-in…", "Ждём вход в браузере…"),
    // All set.
    ("All Set", "Всё готово"),
    ("Start Screen", "Начальный экран"),
    (
        "Flux works with local coding agents by your subscription or key. You can connect several and switch between them.",
        "Flux работает с локальными агентами по вашей подписке или ключу. Можно подключить несколько и переключаться между ними.",
    ),
    (
        "No agent connected yet. You can connect one later: Settings → Agents.",
        "Агент ещё не подключён. Это можно сделать позже: Настройки → Агенты.",
    ),
    ("not signed in", "вход не выполнен"),
    (
        "Open a project folder. Flux finds its git, languages and agent sessions by itself. The guide stays in Help → Welcome Guide.",
        "Откройте папку проекта. Flux сам найдёт в ней git, языки и сессии агентов. Гайд всегда под рукой: Справка → Гайд по Flux.",
    ),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
