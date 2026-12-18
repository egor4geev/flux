use std::collections::HashSet;

use flux_agent::{EntryId, EntryKind, Session, ToolCall, ToolEntry, ToolState};
use flux_plugin::claude_remote::{RemoteEvent, RemoteImage, RemoteSteps};

pub(in crate::agents::services::hub) fn text_event(
    session: &str,
    message: u64,
    text: &str,
    done: bool,
) -> RemoteEvent {
    RemoteEvent::Text {
        session: session.to_string(),
        message,
        text: text.to_string(),
        done,
    }
}

pub(in crate::agents::services::hub) fn steps_event(
    session: &str,
    steps: RemoteSteps,
) -> RemoteEvent {
    RemoteEvent::Steps {
        session: session.to_string(),
        steps,
    }
}

/// Historical generations are marked by id without copying their image bytes.
pub(in crate::agents::services::hub) fn completed_generations(
    model: &Session,
) -> impl Iterator<Item = (EntryId, &ToolEntry)> {
    model.entries.iter().filter_map(|entry| {
        let EntryKind::Tool(tool) = &entry.kind else {
            return None;
        };
        (matches!(tool.call, ToolCall::ImageGeneration { .. }) && tool.state == ToolState::Done)
            .then_some((entry.id, tool.as_ref()))
    })
}

/// Collects newly completed generated images from non-private, non-flow sessions for Plugin API
/// 0.11 (`agent-images`). User attachments, non-generation tool media (such as `fluxgram_view_media`),
/// failed steps, already-posted entries, and private sessions are excluded (ADR-046).
pub(in crate::agents::services::hub) fn collect_generated_images(
    model: &Session,
    already_posted: &HashSet<EntryId>,
    allow_images: bool,
) -> Vec<(EntryId, Vec<RemoteImage>)> {
    if !allow_images {
        return Vec::new();
    }
    let mut batches = Vec::new();
    for (entry_id, tool) in completed_generations(model) {
        if already_posted.contains(&entry_id) {
            continue;
        }
        let ToolCall::ImageGeneration {
            prompt,
            revised_prompt,
            ..
        } = &tool.call
        else {
            continue;
        };
        let Some(result) = tool.result.as_ref().filter(|r| !r.is_error) else {
            continue;
        };
        let caption_text = {
            let p = prompt.trim();
            if !p.is_empty() {
                Some(p.to_string())
            } else {
                revised_prompt
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            }
        };
        let images: Vec<RemoteImage> = result
            .images
            .iter()
            .enumerate()
            .filter(|(_, img)| !img.data.is_empty())
            .map(|(idx, img)| {
                let media_type = if img.media_type.trim().is_empty() {
                    "image/png".to_string()
                } else {
                    img.media_type.clone()
                };
                RemoteImage {
                    filename: Some(crate::agents::transcript::tool_image_filename(
                        tool,
                        idx,
                        &media_type,
                    )),
                    caption: if idx == 0 { caption_text.clone() } else { None },
                    media_type,
                    data: img.data.to_vec(),
                }
            })
            .collect();
        if !images.is_empty() {
            batches.push((entry_id, images));
        }
    }
    batches
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_agent::{AgentId, ImageAttachment};
    use serde_json::json;
    use std::path::PathBuf;
    use std::time::Instant;

    #[test]
    fn collect_generated_images_only_forwards_completed_non_private_generations() {
        use flux_agent::session::{Entry, ToolResult, UserEntry};
        let mut model = Session::new(AgentId::from("chatgpt"), PathBuf::from("/project"));
        // 1. User-supplied image must NEVER be forwarded.
        model.entries.push(Entry {
            id: 1,
            kind: EntryKind::User(UserEntry {
                text: "look".into(),
                images: vec![ImageAttachment {
                    media_type: "image/png".into(),
                    data: vec![1, 2, 3].into(),
                }],
                at: None,
                uuid: None,
                queued: false,
                cancelled: false,
            }),
        });
        // 2. Non-generation MCP tool image (e.g. fluxgram_view_media) must NOT be forwarded.
        model.entries.push(Entry {
            id: 2,
            kind: EntryKind::Tool(Box::new(ToolEntry {
                started: Instant::now(),
                tool_use_id: "mcp-1".into(),
                name: "mcp__flux__fluxgram_view_media".into(),
                call: ToolCall::Mcp {
                    server: "flux".into(),
                    tool: "fluxgram_view_media".into(),
                },
                input: json!({}),
                state: ToolState::Done,
                result: Some(ToolResult {
                    text: String::new(),
                    structured: None,
                    is_error: false,
                    images: vec![ImageAttachment {
                        media_type: "image/jpeg".into(),
                        data: vec![4, 5, 6].into(),
                    }],
                    diffs: Vec::new(),
                }),
                children: Vec::new(),
                task: None,
            })),
        });
        // 3. Running or failed ImageGeneration must NOT be forwarded.
        model.entries.push(Entry {
            id: 3,
            kind: EntryKind::Tool(Box::new(ToolEntry {
                started: Instant::now(),
                tool_use_id: "gen-running".into(),
                name: "image_generation".into(),
                call: ToolCall::ImageGeneration {
                    prompt: "wip".into(),
                    revised_prompt: None,
                    saved_path: None,
                },
                input: json!({}),
                state: ToolState::Running,
                result: Some(ToolResult {
                    text: String::new(),
                    structured: None,
                    is_error: false,
                    images: vec![ImageAttachment {
                        media_type: "image/png".into(),
                        data: vec![7, 8].into(),
                    }],
                    diffs: Vec::new(),
                }),
                children: Vec::new(),
                task: None,
            })),
        });
        // 4. Completed ImageGeneration IS forwarded with caption and filename.
        model.entries.push(Entry {
            id: 4,
            kind: EntryKind::Tool(Box::new(ToolEntry {
                started: Instant::now(),
                tool_use_id: "gen-ok".into(),
                name: "image_generation".into(),
                call: ToolCall::ImageGeneration {
                    prompt: "A glowing moon".into(),
                    revised_prompt: Some("Detailed moon".into()),
                    saved_path: Some(PathBuf::from("/tmp/moon.png")),
                },
                input: json!({}),
                state: ToolState::Done,
                result: Some(ToolResult {
                    text: String::new(),
                    structured: None,
                    is_error: false,
                    images: vec![ImageAttachment {
                        media_type: "image/png".into(),
                        data: vec![0x89, b'P', b'N', b'G'].into(),
                    }],
                    diffs: Vec::new(),
                }),
                children: Vec::new(),
                task: None,
            })),
        });

        let mut posted = HashSet::new();
        // Private sessions forward nothing.
        assert!(collect_generated_images(&model, &posted, false).is_empty());

        // Allowed sessions forward only entry #4.
        let batches = collect_generated_images(&model, &posted, true);
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].0, 4);
        assert_eq!(batches[0].1.len(), 1);
        assert_eq!(batches[0].1[0].media_type, "image/png");
        assert_eq!(batches[0].1[0].filename.as_deref(), Some("moon.png"));
        assert_eq!(batches[0].1[0].caption.as_deref(), Some("A glowing moon"));

        // Already-posted entries are not emitted again.
        posted.extend(completed_generations(&model).map(|(id, _)| id));
        assert_eq!(posted, HashSet::from([4]));
        assert!(collect_generated_images(&model, &posted, true).is_empty());
    }
}
