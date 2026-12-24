//! Release 0.10.0: the window of Settings — its sections, the search, the changed parameters, the reset — and
//! the pages System, Notifications, Editor, Language Servers and Version Control (part 3A).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // The groups of the sidebar.
    ("Basics", "Основные"),
    ("Coding", "Разработка"),
    ("Extensions", "Расширения"),
    // Pages.
    ("All Agents", "Все агенты"),
    ("Panels", "Панели"),
    // Values in words (`flux_base::params`): "Default: on".
    ("on", "включено"),
    ("off", "выключено"),
    ("not set", "не задано"),
    ("empty", "пусто"),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
