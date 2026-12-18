use std::time::Duration;

use crate::flows::view::ai_builder::{AiBuilderMode, fake_ai_build_flow};

pub(in crate::flows::services::builder_fake) fn step() -> Duration {
    let ms = std::env::var("FLUX_FLOW_FAKE_STEP_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(120);
    Duration::from_millis(ms)
}

/// The reply to the `turn`th message `text`: thoughts and the answer.
pub(in crate::flows::services::builder_fake) fn script(
    turn: u32,
    text: &str,
) -> (&'static str, String) {
    if turn == 0 {
        return (
            "Разбираю запрос: нужен запуск по расписанию и отчёт.",
            "Уточню пару моментов:\n\n\
             1. Как часто запускать — каждый час или по будням в 9:00?\n\
             2. Куда присылать отчёт — только во Flux или ещё и в Flux Remote?"
                .to_string(),
        );
    }
    let lower = text.to_lowercase();
    if lower.contains("сломан") || lower.contains("broken") {
        let cyclic = r#"{
  "name": "Сломанный сценарий",
  "nodes": [
    { "id": "a", "title": "A", "kind": { "type": "flux_op", "op": "notify", "title_template": "x", "body_template": "y", "also_remote": false } },
    { "id": "b", "title": "B", "kind": { "type": "flux_op", "op": "notify", "title_template": "x", "body_template": "y", "also_remote": false } }
  ],
  "edges": [
    { "id": "e1", "from": "a", "from_port": "ok", "to": "b", "to_port": "in" },
    { "id": "e2", "from": "b", "from_port": "ok", "to": "a", "to_port": "in" }
  ]
}"#;
        return (
            "Собираю черновой вариант.",
            format!("Вот черновой вариант.\n\n```flux-flow\n{cyclic}\n```"),
        );
    }
    let flow = fake_ai_build_flow(
        "Проверка проекта по расписанию",
        AiBuilderMode::CreateNew,
        None,
        &[],
        None,
    );
    // The groups go as a real agent writes them: by their blocks, without frames.
    let mut value = serde_json::to_value(&flow).unwrap_or_default();
    value["zones"] = serde_json::json!([
        { "id": "z-prepare", "title": "Подготовка", "tone": "input", "nodes": ["schedule", "worktree"] },
        { "id": "z-work", "title": "Работа агента", "tone": "autonomous", "nodes": ["agent", "check", "notify"] }
    ]);
    let json = serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".into());
    (
        "Выбираю блоки: таймер, рабочая копия, агент, проверка, уведомление.",
        format!(
            "Готово: каждый час создаю рабочую копию, агент разбирает задачи, \
             затем проверка проекта и уведомление, если она не прошла.\n\n\
             ```flux-flow\n{json}\n```"
        ),
    )
}
