//! The content of items read: a user message, reasoning, MCP and dynamic tool results, inline
//! questions, the qualified name of an MCP tool.

use base64::Engine;
use flux_agent::ImageAttachment;
use serde_json::Value;

use crate::model::translate::{decode_data_uri, sniff_image_media_type};

pub(in crate::model::translate) fn parse_user_message_content(
    content: &Value,
) -> (String, Vec<ImageAttachment>) {
    let mut texts = Vec::new();
    let mut images = Vec::new();
    for part in content.as_array().into_iter().flatten() {
        match part["type"].as_str().unwrap_or_default() {
            "text" => {
                if let Some(t) = part["text"].as_str() {
                    texts.push(t);
                }
            }
            "image" => {
                if let Some(url) = part["url"].as_str()
                    && let Some(rest) = url.strip_prefix("data:")
                    && let Some(img) = decode_data_uri(rest)
                {
                    images.push(img);
                }
            }
            _ => {}
        }
    }
    (texts.join("\n"), images)
}

pub(in crate::model::translate) fn extract_reasoning_text(item: &Value) -> String {
    let summary: Vec<&str> = item["summary"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if !summary.is_empty() {
        return summary.join("\n\n");
    }
    let content: Vec<&str> = item["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    content.join("\n\n")
}

pub(in crate::model::translate) fn extract_mcp_content(
    content: &Value,
) -> (String, Vec<ImageAttachment>) {
    let mut texts = Vec::new();
    let mut images = Vec::new();
    for block in content.as_array().into_iter().flatten() {
        match block["type"].as_str().unwrap_or_default() {
            "text" => {
                if let Some(t) = block["text"].as_str() {
                    texts.push(t.to_string());
                }
            }
            "image" => {
                if let Some(data) = block["data"].as_str()
                    && let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data)
                {
                    let mime = block["mimeType"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| sniff_image_media_type(&bytes));
                    images.push(ImageAttachment {
                        media_type: mime.to_string(),
                        data: flux_agent::picture_store::from_bytes(mime, bytes),
                    });
                }
            }
            _ => {}
        }
    }
    (texts.join("\n"), images)
}

pub(in crate::model::translate) fn extract_dynamic_content(
    items: &Value,
) -> (String, Vec<ImageAttachment>) {
    let mut texts = Vec::new();
    let mut images = Vec::new();
    for block in items.as_array().into_iter().flatten() {
        match block["type"].as_str().unwrap_or_default() {
            "inputText" | "text" => {
                if let Some(t) = block["text"].as_str() {
                    texts.push(t.to_string());
                }
            }
            "inputImage" | "image" => {
                if let Some(url) = block["imageUrl"].as_str().or_else(|| block["url"].as_str())
                    && let Some(rest) = url.strip_prefix("data:")
                    && let Some(img) = decode_data_uri(rest)
                {
                    images.push(img);
                }
            }
            _ => {}
        }
    }
    (texts.join("\n"), images)
}

pub(in crate::model::translate) fn format_inline_questions(questions: &[Value]) -> String {
    let mut lines = Vec::new();
    for q in questions {
        if let Some(title) = q["title"].as_str().filter(|s| !s.is_empty()) {
            lines.push(title.to_string());
        }
        for opt in q["options"].as_array().into_iter().flatten() {
            if let Some(label) = opt.as_str().or_else(|| opt["label"].as_str()) {
                lines.push(format!("- {label}"));
            }
        }
    }
    lines.join("\n")
}

pub(in crate::model::translate) fn qualified_mcp_name(server: &str, tool: &str) -> String {
    if server == flux_agent::mcp::SERVER {
        format!("mcp_{server}_{tool}")
    } else {
        format!("mcp__{server}__{tool}")
    }
}
