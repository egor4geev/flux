//! Prototype-matching demo boards (16) and a 200-board stress dataset for scenarios and tests.

use std::path::PathBuf;

use crate::api::gallery::{BoardCategory, SavedBoardSummary};

/// Reference timestamp matching the prototype's `2026-12-26T16:00:00Z`.
pub const DEMO_NOW_UNIX: i64 = 1_798_300_800;
const DAY: i64 = 86_400;
const HOUR: i64 = 3_600;

type DemoRow = (
    &'static str,
    &'static str,
    Option<&'static str>,
    i64,
    Option<i64>,
    &'static str,
    BoardCategory,
    &'static str,
    &'static str,
    i64,
    (u32, u32),
    bool,
);

const DEMO_ROWS: &[DemoRow] = &[
    (
        "version",
        "План 0.11.0",
        Some("flux"),
        -HOUR,
        Some(0),
        "Четыре беты, два решения, движок системы, доска в чате, галерея, поиск досок.",
        BoardCategory::Dashboard,
        "claude",
        "Flux 0.11.0",
        -1800,
        (1080, 620),
        false,
    ),
    (
        "revenue-dec",
        "Выручка за декабрь",
        Some("polka"),
        -6 * HOUR,
        Some(0),
        "За 26 дней собрано 4,42 млн ₽ (+13,2 % к ноябрю), активных подписок 2 394, средний чек 1 846 ₽, возвраты 3,1 %, Обломов, Моби Дик.",
        BoardCategory::Dashboard,
        "claude",
        "Анализ выручки за декабрь",
        -5 * HOUR,
        (960, 680),
        false,
    ),
    (
        "video",
        "Запись: мимо кнопки",
        Some("polka"),
        -2 * HOUR,
        None,
        "Запись экрана телефон 390x780, сдвиг кнопки вниз на 64 точки, касание попало мимо кнопки.",
        BoardCategory::Video,
        "gemini",
        "Промахиваюсь мимо кнопки",
        -HOUR,
        (900, 660),
        false,
    ),
    (
        "themes",
        "Контраст в темах",
        None,
        -3 * HOUR,
        Some(0),
        "Контраст кнопки и поля во всех восьми темах, порог читаемости 4,5:1, Базовая, Графит, Уголь, Тёплая.",
        BoardCategory::Analysis,
        "gemini",
        "Проверить контраст тем",
        -2 * HOUR,
        (960, 680),
        false,
    ),
    (
        "impact",
        "Затронутое: авторизация",
        Some("flux"),
        -5 * HOUR,
        Some(-DAY),
        "9 модулей под ударом, 65 тестов задето, проверка токена, живые каналы, оплата и вебхуки.",
        BoardCategory::Analysis,
        "claude",
        "Переписать авторизацию",
        -4 * HOUR,
        (880, 660),
        false,
    ),
    (
        "release",
        "Ход выпуска 0.11",
        Some("flux"),
        -DAY,
        Some(-DAY),
        "Бета 1 доска в чате, проверки CI, лимиты агентов Claude Gemini ChatGPT.",
        BoardCategory::Dashboard,
        "claude",
        "Выпуск 0.11.0-beta.1",
        -7 * HOUR,
        (900, 640),
        false,
    ),
    (
        "spring",
        "Стенд пружины",
        None,
        -2 * DAY,
        None,
        "Настройка пружин Liquid Glass, жёсткость, демпфирование, перелёт при открытии панели.",
        BoardCategory::Analysis,
        "claude",
        "Панель открывается вяло",
        -2 * DAY + HOUR,
        (900, 700),
        false,
    ),
    (
        "orders",
        "Разбор /orders",
        Some("polka"),
        -3 * DAY,
        Some(-3 * DAY),
        "Медленный запрос /orders открывается 4 секунды, N+1 выборка и индекс по статусу.",
        BoardCategory::Analysis,
        "chatgpt",
        "Заказы открываются 4 секунды",
        -DAY,
        (900, 620),
        false,
    ),
    (
        "polka",
        "Главная «Полки»",
        Some("polka"),
        -4 * DAY,
        None,
        "Книжный сервис Полка, каждый месяц подбираем и присылаем книги, тариф Одна книга.",
        BoardCategory::Page,
        "gemini",
        "Главная для «Полки»",
        -2 * DAY,
        (1280, 900),
        true,
    ),
    (
        "polka-phone",
        "Главная «Полки», телефон",
        Some("polka"),
        -4 * DAY + 900,
        None,
        "Мобильная версия главной страницы Полки, ширина телефона 390px, кнопка Оформить подписку.",
        BoardCategory::Page,
        "gemini",
        "Главная для «Полки»",
        -4 * DAY + HOUR,
        (390, 760),
        true,
    ),
    (
        "layers",
        "Слои страницы",
        Some("polka"),
        -5 * DAY,
        None,
        "3D разбор слоёв z-index, меню уходит под обложки книг, stacking context.",
        BoardCategory::Scene3d,
        "claude",
        "Меню уходит под обложки",
        -3 * DAY,
        (900, 640),
        false,
    ),
    (
        "explain",
        "План запроса заказов",
        Some("polka"),
        -8 * DAY,
        Some(-8 * DAY),
        "EXPLAIN ANALYZE выборки заказов, последовательное сканирование, составной индекс.",
        BoardCategory::Analysis,
        "chatgpt",
        "Медленная выборка заказов",
        -7 * DAY,
        (840, 680),
        false,
    ),
    (
        "news",
        "Что нового в 0.11",
        Some("flux"),
        -10 * DAY,
        None,
        "Заметка релиза Flux 0.11.0: доска чата, галерея, полоска прогресса, разметка.",
        BoardCategory::Memo,
        "claude",
        "Выпуск 0.11.0-beta.1",
        -9 * DAY,
        (760, 820),
        false,
    ),
    (
        "themes-fixed",
        "Контраст после правок",
        None,
        -15 * DAY,
        Some(-15 * DAY),
        "Повторная проверка контраста тёмных тем после усиления слабых пар до 4,6:1.",
        BoardCategory::Analysis,
        "gemini",
        "Поднять контраст тёмных тем",
        -14 * DAY,
        (960, 680),
        false,
    ),
    (
        "revenue-nov",
        "Выручка за ноябрь",
        Some("polka"),
        -26 * DAY,
        Some(-26 * DAY),
        "Итог ноября 4,52 млн ₽ (+6,9 % к октябрю), возвраты 3,7 %, средний чек 1 864 ₽, тариф Одна книга 1 490 ₽, Анна Каренина, Обломов.",
        BoardCategory::Dashboard,
        "claude",
        "Итоги подписки за ноябрь",
        -23 * DAY,
        (960, 680),
        false,
    ),
    (
        "impact-safe",
        "Авторизация: с защитой оплаты",
        Some("flux"),
        -34 * DAY,
        Some(-34 * DAY),
        "Периметр переписывания auth с блокировкой изменений в оплате и ролях.",
        BoardCategory::Analysis,
        "claude",
        "Периметр переписывания auth",
        -32 * DAY,
        (880, 660),
        false,
    ),
];

/// Returns the 16 prototype boards from `playground/flux-board/src/js/saved.js`.
pub fn demo_boards(now: i64) -> Vec<SavedBoardSummary> {
    DEMO_ROWS
        .iter()
        .map(|row| from_demo_row(*row, now))
        .collect()
}

fn from_demo_row(row: DemoRow, now: i64) -> SavedBoardSummary {
    let (id, title, project, saved_off, data_off, text, cat, agent, chat, opened_off, aspect, site) =
        row;
    let project_name = project.unwrap_or("flux");
    SavedBoardSummary::new(
        id,
        title,
        project.map(|p| PathBuf::from(format!("/work/{p}"))),
        project_name,
        now + saved_off,
        data_off.map(|off| now + off),
        text,
        Some(format!("snap-{id}")),
    )
    .with_category(cat)
    .with_agent(
        agent,
        match agent {
            "claude" => "Claude",
            "gemini" => "Gemini",
            _ => "ChatGPT",
        },
    )
    .with_chat_title(chat)
    .with_opened_at(now + opened_off)
    .with_aspect_size(aspect.0, aspect.1)
    .with_site(site)
}

/// Generates `count` diverse boards (e.g. 200) for virtualization and scroll stress testing.
pub fn stress_boards(now: i64, count: usize) -> Vec<SavedBoardSummary> {
    let base = demo_boards(now);
    let projects = ["flux", "polka", "aurora", "studio"];
    let agents = ["claude", "gemini", "chatgpt"];
    let cats = BoardCategory::FILTER_ALL;
    let shapes = [
        (1080, 620),
        (960, 680),
        (880, 660),
        (760, 820),
        (1200, 760),
        (420, 740),
    ];

    (0..count)
        .map(|i| {
            if i < base.len() {
                return base[i].clone();
            }
            let shared = i % 9 == 0;
            let project = projects[i % projects.len()];
            let agent = agents[i % agents.len()];
            let cat = cats[i % cats.len()];
            let shape = shapes[i % shapes.len()];
            let saved = now - (i as i64) * 5 * HOUR;
            let data = (i % 2 == 0).then_some(saved - ((i % 6) as i64) * DAY);
            let is_site = cat == BoardCategory::Page;
            let key = format!("stress-{}-{}", i % 12, if is_site { "site" } else { "kit" });

            SavedBoardSummary::new(
                format!("board-{i:03}"),
                format!("{} #{:03}", cat.label(), i + 1),
                (!shared).then(|| PathBuf::from(format!("/work/{project}"))),
                project,
                saved,
                data,
                format!("Metric snapshot #{i} for {project}: latency p95, throughput, conversion cohort, Анна Каренина."),
                Some(key),
            )
            .with_category(cat)
            .with_agent(
                agent,
                match agent {
                    "claude" => "Claude",
                    "gemini" => "Gemini",
                    _ => "ChatGPT",
                },
            )
            .with_opened_at(saved + HOUR)
            .with_aspect_size(shape.0, shape.1)
            .with_site(is_site)
        })
        .collect()
}
