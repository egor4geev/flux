//! The `tools` interface: the plugin's tools for Claude.

use crate::api::bindings::flux::plugin::tools;
use crate::runtime::{HostCall, State};
use crate::services::host::tools::valid_image_mime;

/// Maximum images attached to a single tool reply (API 0.10).
const MAX_TOOL_IMAGES: usize = 4;

/// Maximum encoded size per image attached to a tool reply (4 MB).
const MAX_TOOL_IMAGE_BYTES: usize = 4 << 20;

impl tools::Host for State {
    fn respond(&mut self, call: u64, output: tools::ToolOutput) {
        let host = &mut self.host;
        if !host.tool_calls.remove(&call) {
            return host.warn(&format!("tools.respond: the call {call} is gone"));
        }
        host.call(HostCall::ToolRespond {
            call,
            output,
            images: Vec::new(),
        });
    }

    fn respond_with_images(
        &mut self,
        call: u64,
        output: tools::ToolOutput,
        images: Vec<tools::ToolImage>,
    ) {
        let host = &mut self.host;
        if !host.tool_calls.remove(&call) {
            return host.warn(&format!(
                "tools.respond-with-images: the call {call} is gone"
            ));
        }
        let mut kept = Vec::with_capacity(images.len().min(MAX_TOOL_IMAGES));
        for img in images.into_iter().take(MAX_TOOL_IMAGES) {
            if !valid_image_mime(&img.media_type) {
                host.warn(&format!(
                    "tools.respond-with-images: ignoring unsupported media-type \"{}\"",
                    img.media_type
                ));
                continue;
            }
            if img.data.is_empty() || img.data.len() > MAX_TOOL_IMAGE_BYTES {
                host.warn(&format!(
                    "tools.respond-with-images: ignoring image of {} bytes",
                    img.data.len()
                ));
                continue;
            }
            kept.push(img);
        }
        host.call(HostCall::ToolRespond {
            call,
            output,
            images: kept,
        });
    }

    fn confirm(&mut self, call: u64, card: tools::Confirmation) -> Result<(), String> {
        let host = &self.host;
        if !host.tool_calls.contains(&call) {
            return Err(format!("tools.confirm: the call {call} is gone"));
        }
        host.call(HostCall::ToolConfirm {
            call,
            card: Box::new(card),
        });
        Ok(())
    }

    fn call_grants(&mut self, call: u64) -> Vec<String> {
        crate::automation::call_grants(&self.host.id, call)
    }
}
