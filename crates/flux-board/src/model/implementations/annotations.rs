use crate::api::LogicalRect;
use crate::model::structs::board_annotation::BoardAnnotation;

/// Maximum UTF-8 byte length kept for a single user annotation.
pub const MAX_ANNOTATION_BYTES: usize = 2_000;
/// Maximum number of staged annotations held in one composer message.
pub const MAX_STAGED_ANNOTATIONS: usize = 20;

const POPOVER_MARGIN: f32 = 10.;
const PIN_POPOVER_GAP: f32 = 14.;

/// Computes the exact rectangle where an `ObjectFit::Contain` snapshot of `snapshot_size` is drawn
/// inside `stage` in GPUI logical pixels. Falls back to `stage` when no snapshot exists yet.
pub fn content_rect(stage: LogicalRect, snapshot_size: Option<(u32, u32)>) -> LogicalRect {
    if stage.is_empty() {
        return stage;
    }
    let Some((iw, ih)) = snapshot_size.filter(|(w, h)| *w > 0 && *h > 0) else {
        return stage;
    };
    let (iw, ih) = (iw as f32, ih as f32);
    let scale = (stage.width / iw).min(stage.height / ih);
    let width = iw * scale;
    let height = ih * scale;
    LogicalRect {
        x: stage.x + (stage.width - width) * 0.5,
        y: stage.y + (stage.height - height) * 0.5,
        width,
        height,
    }
}

/// Converts a GPUI logical window click position into normalized `[0.0, 1.0]` coordinates inside
/// the board's displayed content rectangle. Returns `None` if the stage is empty or the click lies
/// outside the displayed image.
pub fn point_to_normalized(
    click_x: f32,
    click_y: f32,
    stage: LogicalRect,
    snapshot_size: Option<(u32, u32)>,
) -> Option<(f32, f32)> {
    let content = content_rect(stage, snapshot_size);
    if content.is_empty()
        || !click_x.is_finite()
        || !click_y.is_finite()
        || click_x < content.x
        || click_x > content.x + content.width
        || click_y < content.y
        || click_y > content.y + content.height
    {
        return None;
    }
    let nx = ((click_x - content.x) / content.width).clamp(0., 1.);
    let ny = ((click_y - content.y) / content.height).clamp(0., 1.);
    Some((nx, ny))
}

/// Projects normalized `[0.0, 1.0]` coordinates back into local `(x, y)` pixel offsets inside the
/// stage element for the current stage size and snapshot aspect ratio.
pub fn normalized_to_stage_local(
    nx: f32,
    ny: f32,
    stage: LogicalRect,
    snapshot_size: Option<(u32, u32)>,
) -> (f32, f32) {
    let content = content_rect(stage, snapshot_size);
    let x = (content.x - stage.x) + nx.clamp(0., 1.) * content.width;
    let y = (content.y - stage.y) + ny.clamp(0., 1.) * content.height;
    (x, y)
}

/// Places the note popover beside/below `(pin_x, pin_y)` in stage-local coordinates, flipping
/// above the pin near the bottom edge and clamping inside `[margin, stage - size - margin]`.
pub fn popover_position(
    pin_x: f32,
    pin_y: f32,
    stage_w: f32,
    stage_h: f32,
    pop_w: f32,
    pop_h: f32,
) -> (f32, f32) {
    let max_x = (stage_w - pop_w - POPOVER_MARGIN).max(POPOVER_MARGIN);
    let max_y = (stage_h - pop_h - POPOVER_MARGIN).max(POPOVER_MARGIN);
    let left = (pin_x - 24.).clamp(POPOVER_MARGIN, max_x);
    let below = pin_y + PIN_POPOVER_GAP;
    let above = pin_y - pop_h - PIN_POPOVER_GAP;
    let top = if below + pop_h + POPOVER_MARGIN <= stage_h {
        below
    } else if above >= POPOVER_MARGIN {
        above
    } else {
        below.clamp(POPOVER_MARGIN, max_y)
    };
    (left, top)
}

/// Human-readable normalized coordinate label (`"42%, 31%"`).
pub fn format_spot_coords(x: f32, y: f32) -> String {
    let px = (x.clamp(0., 1.) * 100.).round() as u32;
    let py = (y.clamp(0., 1.) * 100.).round() as u32;
    format!("{px}%, {py}%")
}

/// Trims and validates user annotation text on UTF-8 char boundaries; returns `None` when empty.
pub fn sanitize_annotation_text(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .filter(|&c| !c.is_control() || c == '\n' || c == '\t')
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.len() <= MAX_ANNOTATION_BYTES {
        return Some(trimmed.to_string());
    }
    let end = trimmed
        .char_indices()
        .map(|(idx, _)| idx)
        .take_while(|&idx| idx <= MAX_ANNOTATION_BYTES)
        .last()
        .unwrap_or(0);
    let cut = trimmed[..end].trim_end();
    (!cut.is_empty()).then(|| cut.to_string())
}

/// Formats staged board annotations plus optional trailing message text into an explicit chat
/// message tagged with the localized "From the board" header.
pub fn format_board_annotations_message(
    annotations: &[BoardAnnotation],
    extra_text: &str,
    header_single: impl Fn(&str) -> String,
    header_many: impl Fn(&str, usize) -> String,
) -> Option<String> {
    if annotations.is_empty() {
        return None;
    }
    let first_title = annotations[0].board_title.as_str();
    let multi_board = annotations
        .iter()
        .any(|a| a.board_id != annotations[0].board_id);
    let header = if annotations.len() == 1 {
        header_single(first_title)
    } else {
        header_many(first_title, annotations.len())
    };
    let mut out = String::from(&header);
    for (idx, item) in annotations.iter().enumerate() {
        out.push('\n');
        let coords = format_spot_coords(item.x, item.y);
        if multi_board {
            out.push_str(&format!(
                "{}. [{} · {}] {}",
                idx + 1,
                item.board_title,
                coords,
                item.text
            ));
        } else {
            out.push_str(&format!("{}. [{}] {}", idx + 1, coords, item.text));
        }
    }
    let extra = extra_text.trim();
    if !extra.is_empty() {
        out.push_str("\n\n");
        out.push_str(extra);
    }
    Some(out)
}

/// Data is separate from the human note and only attached at send time.
pub fn preview_evidence(annotations: &[BoardAnnotation]) -> Option<String> {
    if !annotations
        .iter()
        .any(|a| a.board_id == crate::PREVIEW_ID || a.element.is_some())
    {
        return None;
    }
    let mut out = String::new();
    let mut remaining = 12 * 1024;
    for (index, note) in annotations.iter().enumerate() {
        let Some(element) = &note.element else {
            continue;
        };
        if element.len() > remaining {
            break;
        }
        remaining -= element.len();
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(element) {
            let data = serde_json::json!({"tainted":true,"note":index+1,"element":value});
            out.push('\n');
            out.push_str(&data.to_string());
        }
    }
    Some(out)
}

/// Validate the page-provided rectangle against the actual hit. Keep it
/// normalized so the UI can map it through the same letterboxing as the pin.
pub(crate) fn element_rect(payload: &str, x: f32, y: f32) -> Option<LogicalRect> {
    let data: serde_json::Value = serde_json::from_str(payload).ok()?;
    let b = &data["boundingBox"];
    let v = &data["viewport"];
    let axis = |origin: &str, size: &str, p: f32| {
        let span = v[size].as_f64()?;
        let start = b[origin].as_f64()?;
        let length = b[size].as_f64()?;
        if !(1.0..=100_000.).contains(&span) || !(0.0..=1.0e8).contains(&length) {
            return None;
        }
        let a = (start / span).clamp(0., 1.) as f32;
        let z = ((start + length) / span).clamp(0., 1.) as f32;
        (z > a && (a - 0.001..=z + 0.001).contains(&p)).then_some((a, z - a))
    };
    let (x, width) = axis("x", "width", x)?;
    let (y, height) = axis("y", "height", y)?;
    Some(LogicalRect {
        x,
        y,
        width,
        height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_metadata_is_separate_from_notes_and_bounded() {
        let mut note = BoardAnnotation {
            id: 1,
            board_id: "normal".into(),
            board_title: "Board".into(),
            element: None,
            screenshot: None,
            x: 0.1,
            y: 0.25,
            text: "Change this".into(),
        };
        assert!(preview_evidence(&[note.clone()]).is_none());
        note.element = Some(serde_json::json!({"css":"#restart"}).to_string());
        let target = preview_evidence(&[note.clone()]).unwrap();
        let data: serde_json::Value = serde_json::from_str(&target).unwrap();
        assert_eq!(data["tainted"], true);
        assert_eq!(data["element"]["css"], "#restart");
        note.board_id = crate::PREVIEW_ID.into();
        note.element = Some(
            serde_json::json!({"css":"#order","outerHTML":"<button>pay</button>"}).to_string(),
        );
        let visible = format_board_annotations_message(
            &[note.clone()],
            "",
            |s| s.to_string(),
            |_, _| String::new(),
        )
        .unwrap();
        assert!(visible.contains("Change this") && !visible.contains("#order"));
        let evidence = preview_evidence(&[note.clone()]).unwrap();
        let data: serde_json::Value = serde_json::from_str(&evidence).unwrap();
        assert_eq!(data["tainted"], true);
        assert_eq!(data["element"]["css"], "#order");
        note.element = Some("x".repeat(13000));
        assert!(preview_evidence(&[note]).unwrap().is_empty());
    }

    #[test]
    fn inspected_rect_must_cover_the_click_and_stay_inside_the_viewport() {
        let data = r#"{"boundingBox":{"x":-20,"y":50,"width":60,"height":120},"viewport":{"width":100,"height":100}}"#;
        assert_eq!(element_rect(data, 0.2, 0.7), Some(stage(0., 0.5, 0.4, 0.5)));
        assert_eq!(element_rect(data, 0.9, 0.7), None);
        assert_eq!(element_rect("{}", 0., 0.), None);
    }

    fn stage(x: f32, y: f32, w: f32, h: f32) -> LogicalRect {
        LogicalRect {
            x,
            y,
            width: w,
            height: h,
        }
    }

    #[test]
    fn contain_rect_letterboxes_and_pillarboxes_accurately() {
        // Wide stage (1000x500) holding a 4:3 image (800x600) -> pillarboxed width 666.67.
        let wide = content_rect(stage(100., 50., 1000., 500.), Some((800, 600)));
        assert!((wide.height - 500.).abs() < 0.01);
        assert!((wide.width - (500. * 4. / 3.)).abs() < 0.05);
        assert!((wide.x - (100. + (1000. - wide.width) * 0.5)).abs() < 0.05);
        assert!((wide.y - 50.).abs() < 0.01);

        // Tall stage (400x800) holding a 2:1 image (1000x500) -> letterboxed height 200.
        let tall = content_rect(stage(20., 40., 400., 800.), Some((1000, 500)));
        assert!((tall.width - 400.).abs() < 0.01);
        assert!((tall.height - 200.).abs() < 0.01);
        assert!((tall.x - 20.).abs() < 0.01);
        assert!((tall.y - 340.).abs() < 0.01);
    }

    #[test]
    fn normalized_coordinates_survive_resize_and_ui_scale() {
        let img = Some((960, 680));
        // Click inside the rendered image in Side layout at 100% scale.
        let side_stage = stage(600., 100., 600., 700.);
        let side_content = content_rect(side_stage, img);
        let target_x = side_content.x + side_content.width * 0.25;
        let target_y = side_content.y + side_content.height * 0.75;
        let (nx, ny) = point_to_normalized(target_x, target_y, side_stage, img).unwrap();
        assert!((nx - 0.25).abs() < 0.001);
        assert!((ny - 0.75).abs() < 0.001);

        // Project onto a resized Top layout at 200% UI scale (half logical dimensions).
        let top_stage = stage(10., 40., 360., 180.);
        let top_content = content_rect(top_stage, img);
        let (lx, ly) = normalized_to_stage_local(nx, ny, top_stage, img);
        let expected_x = (top_content.x - top_stage.x) + top_content.width * 0.25;
        let expected_y = (top_content.y - top_stage.y) + top_content.height * 0.75;
        assert!((lx - expected_x).abs() < 0.01);
        assert!((ly - expected_y).abs() < 0.01);

        // A click on a letterbox margin must not place a pin on the page edge.
        assert_eq!(point_to_normalized(900., 105., side_stage, img), None);
        assert_eq!(point_to_normalized(10., 10., side_stage, img), None);
    }

    #[test]
    fn popover_flips_and_clamps_within_narrow_stage() {
        let (x, y) = popover_position(250., 210., 280., 230., 240., 96.);
        assert!(x >= POPOVER_MARGIN && x + 240. <= 280. - POPOVER_MARGIN + 0.01);
        assert!((POPOVER_MARGIN..210.).contains(&y));
    }

    #[test]
    fn sanitize_respects_utf8_boundaries_and_rejects_empty() {
        assert_eq!(sanitize_annotation_text("   \n\t "), None);
        assert_eq!(
            sanitize_annotation_text("  Сделать крупнее\x00 "),
            Some("Сделать крупнее".into())
        );
        let long = "ж".repeat(MAX_ANNOTATION_BYTES);
        let cut = sanitize_annotation_text(&long).unwrap();
        assert!(cut.len() <= MAX_ANNOTATION_BYTES);
        assert!(cut.chars().all(|c| c == 'ж'));
    }

    #[test]
    fn formats_from_board_message_with_coords_and_optional_text() {
        let single = vec![BoardAnnotation {
            element: None,
            screenshot: None,
            id: 1,
            board_id: "tasks".into(),
            board_title: "Дела".into(),
            x: 0.42,
            y: 0.31,
            text: "Увеличить кнопку".into(),
        }];
        let msg = format_board_annotations_message(
            &single,
            "И выровнять отступ",
            |t| format!("С доски · «{t}»"),
            |t, n| format!("С доски · «{t}» (замечаний: {n})"),
        )
        .unwrap();
        assert_eq!(
            msg,
            "С доски · «Дела»\n1. [42%, 31%] Увеличить кнопку\n\nИ выровнять отступ"
        );
        assert_eq!(
            format_board_annotations_message(&[], "hi", |_| String::new(), |_, _| String::new()),
            None
        );
    }
}
