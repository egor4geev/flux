use flux_agent::ToolSpec;
use serde_json::json;

pub(crate) const NAME: &str = "send_remote_photo";

pub(in crate::model::tools) fn spec() -> ToolSpec {
    ToolSpec {
        name: NAME.into(),
        title: "Send Photo to Flux Remote".into(),
        description: "Only when the user asks, send a photo or screenshot to this chat’s linked \
            Flux Remote topic. Supply exactly one of path (a project-relative PNG, JPEG or WebP \
            file, up to 16 MiB) or board_id (a snapshot of a board in this chat). For a screen \
            capture save the image in the project first. Flux asks for confirmation each time. \
            A queued photo is not a delivery receipt."
            .into(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "path": {"type":"string","minLength":1,"maxLength":1024},
                "board_id": {"type":"string","minLength":1,"maxLength":128},
                "caption": {"type":"string","maxLength":512}
            },
            "additionalProperties": false
        }),
        read_only: false,
        self_confirm: true,
    }
}
