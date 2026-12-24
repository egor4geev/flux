use std::sync::Mutex;
use std::time::Duration;

use gpui::{AnyWindowHandle, App, AsyncApp};

use crate::app::services::scenario::{current_target, windows_title_bar};
use crate::base::theme;

/// Headless: a frame every 16 ms, as the display would drive them; a shot a moment after its marker,
/// as the harness takes it (the frame has finished drawing).
pub(in crate::app::services::scenario) const HEADLESS_FRAME: Duration = Duration::from_millis(16);

const HEADLESS_SHOT_DELAY: Duration = Duration::from_millis(500);

/// The frames and the screenshots are Flux's own (`FLUX_SCENARIO_HEADLESS`): the screen is locked
/// (the author is away) or the windows must not depend on the window server. gpui (Flux's patch,
/// `vendor/gpui/FLUX-PATCH.md`) draws a frame on request and renders it offscreen.
pub fn headless() -> bool {
    std::env::var_os("FLUX_SCENARIO").is_some()
        && std::env::var_os("FLUX_SCENARIO_HEADLESS").is_some_and(|value| !value.is_empty())
}

/// Headless: drives the frames of every window, as the display link would (it stops for an
/// occluded window, and a locked screen occludes all of them). The window the steps go to is the
/// active one: menus and popups close when the keyboard leaves them, as on screen.
pub(in crate::app::services::scenario) fn pump_frames(start: AnyWindowHandle, cx: &mut App) {
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(HEADLESS_FRAME).await;
            let Ok(windows) = cx.update(|cx| cx.windows()) else {
                break;
            };
            let target = current_target(start, cx);
            for handle in windows {
                handle
                    .update(cx, |_, window, cx| {
                        window.headless_activate(handle == target, cx);
                        window.headless_frame(cx)
                    })
                    .ok();
            }
        }
    })
    .detach();
}

/// A line of the frame log (`FLUX_SCENARIO_FRAMES`), after the milliseconds since the first one.
pub(in crate::app::services::scenario) fn frame_log(line: &str) {
    use std::io::Write;
    static LOG: Mutex<Option<(std::fs::File, std::time::Instant)>> = Mutex::new(None);
    let Some(path) = std::env::var_os("FLUX_SCENARIO_FRAMES") else {
        return;
    };
    let mut log = LOG.lock().unwrap();
    if log.is_none() {
        match std::fs::File::create(&path) {
            Ok(file) => *log = Some((file, std::time::Instant::now())),
            Err(err) => {
                eprintln!("flux: scenario: the frame log: {err}");
                return;
            }
        }
    }
    if let Some((file, start)) = log.as_mut() {
        let _ = writeln!(file, "{}\t{line}", start.elapsed().as_millis());
    }
}

/// Headless: a moment later, every window rendered offscreen into
/// `<FLUX_SCENARIO_OUT>/<name>-<window id>.png`, over a backdrop standing in for the blurred desktop.
pub(in crate::app::services::scenario) fn capture_later(name: String, cx: &AsyncApp) {
    if !headless() {
        return;
    }
    let Some(dir) = std::env::var_os("FLUX_SCENARIO_OUT") else {
        eprintln!("flux: scenario: FLUX_SCENARIO_OUT isn't set, shot {name} not saved");
        return;
    };
    cx.spawn(async move |cx| {
        cx.background_executor().timer(HEADLESS_SHOT_DELAY).await;
        let windows = cx.update(|cx| cx.windows()).unwrap_or_default();
        for window in windows {
            let image = window
                .update(cx, |_, window, cx| {
                    let dark = theme::Theme::get(cx).appearance == theme::Appearance::Dark;
                    let width = f32::from(window.bounds().size.width);
                    let ui_scale = window.ui_scale();
                    window.render_to_image(cx).map(|image| {
                        let device = image.width() as f32 / width.max(1.);
                        let mut image = over_backdrop(image, dark);
                        if !windows_title_bar() {
                            paint_traffic_lights(&mut image, device, ui_scale);
                        }
                        image
                    })
                })
                .ok()
                .flatten();
            let Some(image) = image else {
                eprintln!("flux: scenario: shot {name}: the window wasn't rendered");
                continue;
            };
            let file = format!("{name}-{}.png", window.window_id().as_u64());
            let path = std::path::Path::new(&dir).join(file);
            if let Err(err) = image.save(&path) {
                eprintln!("flux: scenario: can't save {}: {err}", path.display());
            }
        }
    })
    .detach();
}

/// The offscreen render has premultiplied alpha and nothing behind the glass: it is put over a
/// plain backdrop of the theme's appearance.
fn over_backdrop(mut image: image::RgbaImage, dark: bool) -> image::RgbaImage {
    let backdrop: [f32; 3] = if dark {
        [30., 32., 38.]
    } else {
        [214., 218., 226.]
    };
    for pixel in image.pixels_mut() {
        let alpha = f32::from(pixel[3]) / 255.;
        for (channel, back) in pixel.0.iter_mut().take(3).zip(backdrop) {
            *channel = (f32::from(*channel) + back * (1. - alpha))
                .round()
                .min(255.) as u8;
        }
        pixel[3] = 255;
    }
    image
}

/// macOS draws the traffic lights itself, so the offscreen render hasn't got them: they are painted
/// where Flux puts them ([`crate::base::ui_scale::traffic_lights`], kept inside the system's title bar as
/// gpui keeps them), in the system's colors — a shot looks like the window (README screenshots).
fn paint_traffic_lights(image: &mut image::RgbaImage, device: f32, ui_scale: f32) {
    /// The button's frame, the circle in it, the step between buttons and the height of the
    /// system's title bar, in points (macOS 27; 28 before it).
    const FRAME: f32 = 14.;
    const DIAMETER: f32 = 13.5;
    const STEP: f32 = 23.;
    const SYSTEM_TITLE_BAR: f32 = 32.;
    const COLORS: [[f32; 3]; 3] = [[255., 95., 87.], [254., 188., 46.], [40., 200., 64.]];
    let origin = crate::base::ui_scale::traffic_lights(ui_scale);
    let left = f32::from(origin.x);
    let top = f32::from(origin.y).min(SYSTEM_TITLE_BAR - FRAME);
    let radius = DIAMETER / 2. * device;
    let (width, height) = image.dimensions();
    for (index, color) in COLORS.iter().enumerate() {
        let center_x = (left + FRAME / 2. + STEP * index as f32) * device;
        let center_y = (top + FRAME / 2.) * device;
        let rows = (center_y - radius - 1.).max(0.) as u32..(center_y + radius + 2.) as u32;
        for y in rows.filter(|y| *y < height) {
            let columns = (center_x - radius - 1.).max(0.) as u32..(center_x + radius + 2.) as u32;
            for x in columns.filter(|x| *x < width) {
                let distance = ((x as f32 + 0.5 - center_x).powi(2)
                    + (y as f32 + 0.5 - center_y).powi(2))
                .sqrt();
                let coverage = (radius + 0.5 - distance).clamp(0., 1.);
                if coverage == 0. {
                    continue;
                }
                let pixel = image.get_pixel_mut(x, y);
                for (channel, value) in pixel.0.iter_mut().take(3).zip(color) {
                    *channel =
                        (f32::from(*channel) * (1. - coverage) + value * coverage).round() as u8;
                }
            }
        }
    }
}
