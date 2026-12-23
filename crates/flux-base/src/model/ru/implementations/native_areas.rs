//! Release 0.10.0: the areas of tabs (part 2A).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // The menu of a tab, the tree's menu.
    ("Open on the Left", "Открыть слева"),
    ("Open on the Right", "Открыть справа"),
    ("Move to the Center", "Переместить в центр"),
    ("Close Others", "Закрыть другие"),
    ("Close Tabs to the Right", "Закрыть вкладки справа"),
    ("Close All Tabs", "Закрыть все"),
    ("Show in Project Tree", "Показать в дереве проекта"),
    // The palette.
    ("Open On The Left", "Открыть слева"),
    ("Open On The Right", "Открыть справа"),
    ("Move To The Center", "Переместить в центр"),
    ("Close Tabs To The Right", "Закрыть вкладки справа"),
    ("Show In Project Tree", "Показать в дереве проекта"),
    ("Next Area", "Следующая область вкладок"),
    ("Previous Area", "Предыдущая область вкладок"),
    ("Open Left", "Открыть слева"),
    ("Open Right", "Открыть справа"),
    // The areas.
    (
        "Close the area — its tabs go to the center",
        "Закрыть область — вкладки перейдут в центр",
    ),
    (
        "The areas will stand side by side once the window is wider",
        "Области встанут рядом, когда окно станет шире",
    ),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
