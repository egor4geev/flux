# gpui 0.2.2 with Flux's patch

This is gpui 0.2.2 from crates.io (`src/`, `build.rs`, `resources/`; the examples, tests and
dev-dependencies are left out of `Cargo.toml`), used by Flux through `[patch.crates-io]` in the
workspace's `Cargo.toml`. Every change is marked in the code with a `Flux patch` comment;
`flux.patch` is the whole difference from the published crate.

## Flux's changes

- **Single-line truncation at measured width** (2026-12-28). `TextSource::shape` (`src/elements/text.rs`)
  checks the actual kerned shaped width before accepting `line_wrapper.truncate_line`'s cut: unkerned
  per-character sums could exceed the shaped width by 1–2 px and truncate shrink-to-fit labels like
  «Работает…» to «Работае…» even with ample space. Whether anything was cut is told by the text itself,
  not by its length in bytes (2027-01-01): “…” takes three, and English labels that lost one to three
  letters stayed cut. Test: `a_truncated_text_keeps_itself_at_its_own_measured_width`; the test platform
  measures without real fonts, so look at an English window too.

- **Pointer routing for native surfaces** (2026-12-28). A NativeSurface hitbox
  marks the live stage in prepaint order. Window::native_surface_overlays returns
  the clipped bounds of blocking views above it during paint, including deferred
  popovers. The host excludes each rectangle independently on both platforms.

- **Native surfaces** (2026-12-26). `Window::paint_native_surface` punches a rounded opening
  for a ready native view under the GPUI layer. The CPU uses the last padding word of
  `Background` to select destination-out for the cutout. Metal and DirectX split runs at
  the change of blend mode so later quads can cover the opening. The shader layout stays
  the same. On macOS GPUIView registers `fluxSetNativeRect:` and `hitTest:` at creation.
  The rect is in the parent view's points and is empty until a page can receive input.
  Clear it before hiding the page or taking down its view. `GPUIView` also returns `YES`
  from `acceptsFirstResponder` so clicking back into GPUI returns AppKit's responder from
  a sibling `WKWebView`. On Windows, clicking the parent while a child view holds
  the keyboard returns focus to GPUI before the input callback runs. Check overlays, zoom, switching tabs and restoring a hidden page
  on both platforms.

- **Warnings** (`src/taffy.rs`): `f32` literals in `to_grid_repeat` (two warnings of newer rustc).
- **Interface scale** (part 10.4, `crates/flux-app/src/ui_scale.rs`): the whole window larger or
  smaller, as zooming a web page — Zoom IDE of JetBrains IDEs. gpui 0.2.2 can only change the
  `rem` size, and Flux lays out in pixels.
  - `src/window.rs`: `Window::ui_scale` / `Window::set_ui_scale(scale, cx)`. The window lays out a
    viewport `scale` times smaller than its content size and draws it with the display's scale
    factor times `scale` (`bounds_changed`), so text, SVGs, images, borders and shadows scale
    together and are rasterized sharp at the new size. The pointer keeps its place on the screen.
  - Positions from the platform are in window points: the `on_input` callback divides them by the
    scale (`scale_platform_input`: mouse down / up / move / exit, the scroll wheel's position and its
    pixel delta — line deltas stay — file drops and the position of a pinch; keys untouched). Positions given to the
    platform are multiplied: `resize`, `show_window_menu`, the IME position of
    `invalidate_character_coordinates`; in `src/platform.rs` the `PlatformInputHandler` multiplies
    `bounds_for_range` (the input method's candidate window) and divides the point of
    `character_index_for_point`. The window's bounds, the displays and `window_min_size` stay in
    the screen's points.
  - `dispatch_event` itself is not scaled: synthetic events (tests, `simulate_*`) are already in
    the window's pixels.
- **Traffic lights** (macOS): `PlatformWindow::set_traffic_light_position` (default: nothing; mac:
  stores the position and moves the buttons) and `Window::set_traffic_light_position`, in window
  points, as `TitlebarOptions::traffic_light_position` — Flux keeps them in the middle of its title
  bar at any scale. `move_traffic_light` (`src/platform/mac/window.rs`) keeps the buttons inside the
  system title bar: lower, they were cut off and didn't take clicks.
- **Input rate** (2026-10-16, from upstream gpui — zed-industries/zed#45369): gpui 0.2.2 kept a
  window presenting its unchanged scene at the display's rate for a second after *any* input, to
  keep ProMotion from lowering the refresh rate; an idle Flux window presented ~120 frames a second
  with no keyboard or mouse input for minutes (~33–52 % of the M5's GPU). `src/window.rs`:
  `InputRateTracker` — only input that invalidated the window counts (`WindowInvalidator::update_count`,
  compared before and after `dispatch_event`), and only fast input (6 within 100 ms, 60 a second)
  keeps the window presenting, for a second after the last burst.
- **Animation rate** (2026-10-16, `src/elements/animation.rs`): a repeating animation (`repeat()` —
  Flux's pulses that say something runs) asked for every frame, so a pulse redrew the whole window
  at the display's 120 Hz for as long as it showed (a working Claude session: ~23 % of the main
  thread, ~60 % of the GPU). Now it notifies its view on a timer, 30 times a second, on a grid shared
  by all repeating animations (one tick per view, however many pulses it has); the phase still comes
  from the clock. One-shot animations — transitions — keep every frame. `until_next_animation_tick`
  (public) gives the grid to redraws that should land in the same frames: Flux's Claude session
  redraws streamed text on it (`crates/flux-app/src/claude_session.rs`, `redraw_on_tick`).
- **Headless scenario frames** (`crates/flux-app/src/scenario.rs`, `FLUX_SCENARIO_HEADLESS`): a
  locked screen stops the display link of every window, and the window server won't capture
  them. `Window::headless_frame` does what the platform's frame callback does, without presenting
  (next-frame callbacks, `draw` when dirty) and says whether it drew; `observe_frames(fn(WindowId,
  Duration))` is told of every frame `Window::draw` draws and how long it took (FluxGram part 1:
  the scenarios' frame log, `FLUX_SCENARIO_FRAMES`); `Window::render_to_image` renders the current frame
  offscreen (`PlatformWindow::render_to_image`, default `None`; mac: `MetalRenderer::render_to_image`
  into a texture of the drawable's size, read back as RGBA with premultiplied alpha). For that
  `draw_primitives` and `new_command_encoder` take the target texture instead of the drawable.
  `Window::headless_activate` makes a window the active one, or not, as the platform's callback
  does: a headless window never becomes key, and without it nothing heard that the focus had left.

- **Quitting from the Dock and at the end of the session** (part 10.5, `crates/flux-app/src/workspace.rs`):
  gpui 0.2.2's app delegate had no `applicationShouldTerminate:`, so Quit in the Dock or its menu,
  logging out, restarting and shutting down terminated Flux at once — unsaved documents were lost.
  - `src/platform.rs`: `Platform::on_quit_requested(callback)` and `Platform::cancel_quit()` (default:
    nothing). `src/app.rs`: `App::on_quit_requested(callback)` (the callback gets `&mut App`; when the
    app is borrowed — a nested run loop inside an update — it is asked again 50 ms later) and
    `App::cancel_quit()`.
  - `src/platform/mac/platform.rs`: the delegate's `applicationShouldTerminate:` returns "now" once
    the app has decided (`Platform::quit` sets `quit_approved`) or without a callback; otherwise it
    sets `quit_pending`, runs the callback as a separate main queue task and returns
    `NSTerminateLater`. AppKit then runs its run loop in `NSModalPanelRunLoopMode`, where the main
    dispatch queue (gpui's tasks, frames, timers) and window events keep working, so Flux's own
    dialogs ask their questions. `Platform::quit` answers a pending request with
    `replyToApplicationShouldTerminate:YES` (a `terminate:` sent during the wait would terminate at
    once, unasked); `Platform::cancel_quit` answers `NO`. Both replies go through the main queue,
    outside any borrow of the app (termination runs `applicationWillTerminate:` → `on_app_quit`).
  - The wait must not start inside a main queue task (the run loop doesn't serve the main queue
    nested in one of its tasks): the system's quit events come from the run loop, and gpui sends
    `terminate:` only after `Platform::quit`. Flux's scenario step `app-terminate` sends it from a run
    loop timer for the same reason.

- **Windows: the title bar and the end of the session** (part 10.9,
  `crates/flux-app/src/title_bar.rs`, `crates/flux-app/src/workspace.rs`).
  - The title bar's top edge: Flux's title bar is the window's caption (`WindowControlArea::Drag`)
    and reaches the window's top edge, where gpui itself answers `WM_NCHITTEST` with `HTTOP` (the
    custom frame has no top border). gpui 0.2.2 answered with the control area first, so the window
    couldn't be resized from its top edge. `src/platform/windows/events.rs` (`handle_hit_test_msg`):
    a drag area now gives way to the resize edges and is the answer only where none of them is; the
    window buttons (`Min`, `Max`, `Close`) still answer first.
  - The end of the session: signing out, restarting and shutting down, Windows ends a process once
    its windows have answered `WM_QUERYENDSESSION` and `WM_ENDSESSION` — with no `WM_CLOSE`, no
    `WM_DESTROY` and no end of gpui's run loop, after which the quit callback runs (`on_app_quit`):
    the state of Flux's windows wasn't saved. `src/platform/windows/events.rs`: `WM_ENDSESSION` with
    `wParam` true (the session does end) sends `WM_GPUI_END_SESSION` to the platform's window;
    `src/platform/windows/platform.rs` (`handle_end_session`) takes the quit callback and runs it —
    once for all the windows, and not again if the run loop ends after all. `WM_QUERYENDSESSION`
    keeps Windows' answer, yes: unlike macOS, the end of the session doesn't ask about unsaved
    documents (Windows waits for an answer only a few seconds, then offers to end the session
    anyway).

- **Motion** (2026-10-28, `crates/flux-app/src/motion.rs`): the author asked for lively, Liquid
  Glass-like animations; gpui 0.2.2 can animate a style (`with_animation`) but can't scale or move
  what an element paints, and its hover and press styles switch at once.
  - `src/style.rs`, `src/styled.rs`: `Style::transform_scale`, `transform_origin` (fractions of the
    element's size, the middle by default) and `transform_translate` — `Styled::transform_scale`,
    `transform_origin`, `transform_translate`. Paint only: layout and hitboxes keep the real
    bounds, so a popover that grows out of its anchor is clickable where it will be.
  - `src/window.rs`: `Window::with_element_scale` / `with_element_transform` keep a uniform
    transform (`p' = p · scale + offset`, nested ones composed) that every `paint_*` applies: the
    bounds of quads, shadows, paths, underlines, glyphs, SVGs, images and surfaces, their corner
    radii, borders, blur and thickness, and the content mask (masks pushed inside scale with the
    content; the mask in effect where the transform began clips in the window's space, as CSS
    clips a transformed element by its ancestors). Glyphs, SVGs and images keep their raster and
    are stretched by the sampler, so an animation doesn't rasterize a new size every frame; a
    rotated SVG's matrix is conjugated into the scaled space. `Interactivity::paint` applies an
    element's transform around its opacity (`with_style_paint_effects`).
  - `src/elements/div.rs`: `set_interaction_transitions` — the hover (`hover`, `group_hover`) and
    press (`active`, `group_active`) styles of elements with an id fade in and out: background
    (solid), border and text colors, opacity, scale and move are mixed between the style without
    and with them (`mix_styles`, straight-alpha colors: a transparent end fades the other's alpha
    only); everything else switches at once, as before. The fade lives in
    `InteractiveElementState::interaction_fades`, so an element without an id switches at once;
    a reversed fade starts from where it was; the release may overshoot (a spring: a pressed button
    springs back past its size). Unset (the default), nothing fades — stock behaviour.
  - `src/window.rs`: `Window::with_inert` — hitboxes inserted inside get an empty content mask
    (the bounds stay for whoever measures with them): a popover fading out after it closed is
    drawn but takes no hover, clicks, wheel or tooltips.
  - `src/elements/div.rs` (2026-10-29): `Interactivity::clear_interaction_styles` drops the hover
    and press styles set so far and the group the element names — an unavailable button neither
    lights up nor springs (`ui::available`).
  - Tooltips (2026-10-29): `set_tooltip_transitions(TooltipTransitions { handoff, exit, easing })`
    (`src/elements/div.rs`; `None`, the default — stock behaviour). A tooltip asked for while
    another one shows, or less than `handoff` after one went because the mouse left its element,
    shows without the 500 ms delay (`handle_tooltip_mouse_move`, `Window::tooltip_warm`); not
    after a click or the wheel hid one (`tooltip_dismissed`). A press cancels one still on its
    way (2026-12-23), so it never covers the menu the press opens. The builder sees
    `Window::tooltip_handoff()` — Flux's tooltip then only fades in. `src/window.rs`: the tooltip
    drawn last frame is kept (`shown_tooltip`); once it is gone it fades out for `exit` where it
    was, inert (`prepaint_leaving_tooltip`, painted with its opacity); a new tooltip, a prompt or
    a drag drops it.

- **Scroll axis** (2026-10-29): a trackpad's swipe down always moves a little sideways too, and every
  scroll container under the pointer takes the event — a plugin board (a row scrolling sideways
  around lanes scrolling down, `crates/flux-app/src/plugin_view.rs`) slid left and right under
  every swipe down. Now a gesture keeps to its predominant axis, as native scroll views do.
  - `src/window.rs`: `ScrollGesture` (public, unit-tested in `plugin_view.rs` — the crate's own
    tests need the dev-dependencies left out), kept by the window and updated in `dispatch_event`
    before the listeners. A trackpad gesture's axis is decided once it has moved 4 px (until then
    each event goes its own way), sideways only when that movement is 1.2 times larger, and kept
    through the gesture and its momentum until `TouchPhase::Started` — or a 300 ms pause, for a
    device with precise deltas but no phases. A mouse wheel's step is a gesture by itself (macOS
    sends Shift+wheel sideways).
  - `src/elements/div.rs` (`paint_scroll_listener`): an element takes only the movement along the
    gesture's axis; with `allow_concurrent_scroll`, all of it. gpui's turning a scroll along the
    other axis into the element's own (a wheel scrolls a tab strip sideways) stays: an element
    that must not do it sets `restrict_scroll_to_axis` (Flux's board row and plugin trees).
    Elements with their own wheel listeners (the editor, the terminal) get the events unchanged.

- **Runtime shaders on Windows** (2026-10-30, part 10.9, `scripts/bundle-windows.sh`): gpui 0.2.2
  compiles its HLSL with `fxc.exe` in `build.rs` for a release build — only when the build script
  itself runs on Windows — and includes the bytecode from `OUT_DIR`; a debug build compiles the
  source files at runtime from the folder gpui was built in. Flux.exe built on a Mac (mingw-w64)
  had no shaders at all, and a CI runner without the Windows SDK's fxc (ARM64) couldn't build.
  Flux enables `runtime_shaders` (for Metal on macOS); now on Windows it means the same.
  - `src/platform/windows/directx_renderer.rs`, `shader_resources::runtime`: with `runtime_shaders`
    a shader is compiled by `D3DCompile` (d3dcompiler_47.dll, a part of Windows 10 and 11) from the
    HLSL embedded with `include_str!` — `shaders.hlsl` and `color_text_raster.hlsl` (the emoji
    pipeline of `direct_write.rs`), with `alpha_correction.hlsl` put in place of their `#include`
    (a source compiled from memory has no folder to include from) — in every profile, optimized
    as fxc's `/O3` in a release build. Each shader is compiled once per process and kept: every
    window's renderer and the text system share it. Without the feature nothing changes.
  - `build.rs`: with `runtime_shaders` the Windows build doesn't run fxc. The `windows-manifest`
    feature is untouched; Flux turns it off and embeds its own manifest
    (`crates/flux-app/build.rs`).
  - The first change outside `src/`: `flux.patch` now takes `build.rs` too (step 3 below).

- **Files on the clipboard** (2026-11-06, release 0.4.1, `crates/flux-app/src/file_tree.rs`): a
  tester on Windows copied a file in Explorer and pasted it into Flux's project tree — nothing
  happened. gpui 0.2.2 read only text and images (a Finder copy came as its name in plain text;
  Explorer's CF_HDROP as one string of the paths run together) and couldn't write files.
  - `src/platform.rs`: `ClipboardEntry::ExternalPaths(ExternalPaths)`; `ClipboardItem::new_paths`
    (the paths, plus their text, one per line), `ClipboardItem::paths`, and a cut flag —
    `ClipboardItem::with_cut` / `is_cut` (a field of the item, `false` in every gpui constructor).
    Text consumers are unchanged: `text()` of a Finder copy is still the names; of Explorer's, the
    paths one per line. `src/interactive.rs`: `ExternalPaths::new` and `PartialEq`/`Eq`.
  - macOS (`src/platform/mac/platform.rs`): `read_from_clipboard` reads the file URLs first
    (`readObjectsForClasses:` of `NSURL`, file URLs only; a file reference URL becomes its path) and
    puts them ahead of what gpui read before (`read_text_or_image_from_clipboard`, the old body). An
    item with paths is written as Finder's Copy writes it: `writeObjects:` of file `NSURL`s, so
    Finder pastes the files, and the text as the first item's plain text. macOS has no cut of files:
    the flag isn't written and reads back `false`.
  - Windows (`src/platform/windows/clipboard.rs`): CF_HDROP is read first (`decode_dropfiles`; names
    that aren't UTF-16 go through the shell's `DragQueryFileW`) with "Preferred DropEffect" — move
    and not copy is a cut (Explorer's Cut sets move, its Copy copy and link). An item with paths is
    written as Explorer writes it: CF_HDROP (`encode_dropfiles`: `DROPFILES`, UTF-16 names, two NULs
    at the end), "Preferred DropEffect" (move for a cut, else copy) and CF_UNICODETEXT.
    `encode_dropfiles` / `decode_dropfiles` are public (Windows only) for Flux's test in
    `file_tree.rs`, which runs in the Windows CI job (gpui's own tests need the dev-dependencies
    left out).
  - Scenario isolation (macOS): with `FLUX_SCENARIO_PASTEBOARD=<name>` the clipboard is
    `[NSPasteboard pasteboardWithName:]` instead of the general pasteboard (`scenario_pasteboard`),
    so a UI scenario never touches the clipboard of the user working alongside.
  - `src/app.rs`: `App::clear_clipboard` writes an item with no entries (`ClipboardItem::empty`),
    which gpui already turns into `clearContents` on macOS (the scenario pasteboard, if set) and
    `EmptyClipboard` on Windows. Flux clears the clipboard after files that were cut have moved, as
    Explorer does after pasting a cut: Finder and Explorer don't offer files that are gone.
  - `src/window.rs`: `DispatchEventResult` is public, so `Window::dispatch_event` can be called
    outside gpui (Flux's scenario steps `drag-files:` / `drop-files:` drop files with it).

- **Pinch** (2026-11-07, release 0.4.1, `crates/flux-app/src/image_view.rs`): pictures — an image
  tab and the picture popup — zoom with a pinch on the trackpad, as photo viewers do. gpui 0.2.2
  had no pinch or magnify events.
  - `src/interactive.rs`: `PinchEvent { position, delta, modifiers, phase }` — `delta` is the
    magnification of the step (macOS `NSEvent.magnification`: 0.05 is 5 % larger, the new scale is
    the old one times `1 + delta`), `phase` a `TouchPhase` (began — `Started`, ended or cancelled —
    `Ended`). `PlatformInput::Pinch`; a `MouseEvent`, so `Window::on_mouse_event` takes it.
  - `src/window.rs`: `dispatch_event` dispatches it as the other mouse events — the window's mouse
    position and modifiers follow it, the hit test is at its position; `scale_platform_input`
    divides its position by the interface scale (the magnification is a ratio and stays).
  - `src/elements/div.rs`: `on_pinch` (`Interactivity` and `InteractiveElement`), called in the
    bubble phase where scroll wheel listeners are (`Hitbox::should_handle_scroll`); an element with
    one gets a hitbox.
  - macOS: `magnifyWithEvent:` of gpui's view (`src/platform/mac/window.rs`) goes the way of the other
    mouse events; `src/platform/mac/events.rs` turns `NSEventTypeMagnify` into a `PinchEvent`.
  - Windows has no gesture of its own here: a precision touchpad's pinch comes to an app as the
    wheel with Ctrl (`WM_MOUSEWHEEL`), small steps of the wheel's delta, which Flux zooms by as
    Ctrl with the wheel. The Ctrl of such a message may be only in its key state (`MK_CONTROL` in
    `wParam`), not in the keyboard's: `handle_mouse_wheel_msg` (`src/platform/windows/events.rs`)
    takes it from there when the keyboard's Ctrl isn't down (a Ctrl that is stays as read, so AltGr
    isn't taken for Ctrl).

- **Truncated text** (2026-11-18, FluxGram, `crates/flux-app/src/plugin_conversation.rs`): a text
  with `text_overflow` (`truncate()`) kept its first measurement of the frame whatever width taffy
  offered next, and taffy's first call may offer none (`Definite(0)`): a conversation's reply
  quote — in the feed and over the field — came out as "…" for the author and "…" for the text.
  `src/elements/text.rs`: `TextLayoutInner::truncate_width` — the width the text was truncated
  to; a measurement at another width truncates and shapes it again, from the text's own runs
  (`truncate_line` shortens the runs it is given); wrapped text is unchanged.

- **Rounded videos** (2026-11-18, FluxGram part 4, `crates/flux-media/src/video.rs`): a video's
  frames are `CVPixelBuffer`s drawn by `surface` — in the feed with rounded corners, a round video
  message as a circle — and gpui 0.2.2's surface had square corners only (`// TODO: Add support
  for corner_radii`) and ignored the element's opacity.
  - `src/elements/surface.rs`: the corner radii of the element's style (`.rounded(px(8.))`,
    `.rounded_full()`), clamped to the drawn picture as `img` does — they round the picture as
    fitted (`object_fit`), as `img`'s do.
  - `src/window.rs`: `Window::paint_surface(bounds, corner_radii, image_buffer)` — the radii as
    `paint_image` takes them (scaled by the element transform of the Motion patch and the scale
    factor), and the element's opacity. `src/scene.rs`: `PaintSurface::corner_radii`, `opacity`.
  - `src/platform/mac/metal_renderer.rs`: `SurfaceBounds` carries them (no longer `Eq`: the
    opacity is a float); the surface's instance is bound for the fragment stage too, and the space
    reserved for it is `SurfaceBounds`' size (it was the `Surface` element's). `shaders.metal`:
    `surface_fragment` multiplies the alpha by the opacity and by the rounded rectangle's coverage,
    `saturate(0.5 - quad_sdf(...))`, as `polychrome_sprite_fragment` does — antialiased edges, a
    circle for a square with `rounded_full`. Blade's surfaces and Windows' (an empty
    `draw_surfaces`) are untouched.

- **The atlas frees removed images** (2026-11-19, FluxGram part 5,
  `crates/flux-app/src/plugin_conversation/media.rs`): every frame of an animated sticker is a new
  image, and the player drops the one before (`App::drop_image`). gpui 0.2.2's atlas never freed a
  removed image's tile: it counted its texture's images down and released the texture once all of
  them were removed, keeping the removed keys meanwhile. Playing stickers took a new 1024² texture
  every dozen frames, a dozen a second; a texture that also took a lasting image (an avatar, an
  emoji) was never released and its frames' space stayed dead — GPU memory grew by a texture with
  each lasting image drawn while stickers played — and `tiles_by_key` kept an entry for every
  frame.
  - `src/platform/mac/metal_atlas.rs`, `src/platform/windows/directx_atlas.rs`: a texture's space
    is etagere's `AtlasAllocator`, which tracks each tile (the `BucketedAtlasAllocator` frees a
    tile's space only with every tile of its bucket, and a bucket takes at most 4095 tiles in its
    life). `remove` drops the key at once (drawn again, the image gets a new tile) and lists the
    tile as removed; its space goes back to the allocator (`free_tile`) once no frame can sample
    it, and a texture left without tiles is released.
  - When no frame samples a removed tile (macOS): the window's scene drawn before the removal may
    be presented again until the window draws a new one, and the renderer doesn't wait for the GPU
    — a frame may still run while the CPU writes the next one's tiles (`replace_region`). A removed
    tile's last frame is set when the window next asks the atlas for a tile (only its paint does):
    the last frame committed by then. `MetalRenderer::draw` numbers the frames it commits
    (`MetalAtlas::frame_committed`), the command buffer's completion handler reports the GPU's
    progress (`frame_completed`; one queue completes in order), and the tiles whose last frame has
    completed are freed as a frame is committed and before a new tile is allocated.
    `render_to_image` waits for its frame and isn't counted.
  - Windows: Direct3D 11's immediate context keeps the order of uploads and draws, so a removed
    tile is freed as the window begins to draw again (the next `get_or_insert_with`).
    `handle_device_lost` forgets the removed tiles with the textures.
  - `src/app.rs`: `App::drop_image` without `current_window` skipped a window being updated — out
    of `App::windows` while it draws or handles an event — so an image dropped then (Flux's players
    let go of what went out of sight while the conversation renders) stayed in that window's atlas
    for good. Such a window now drops it once the update is over (`App::defer`).
  - `FLUX_LOG=gpui::platform::mac::metal_atlas=debug`: a line for every texture created or
    released, with the atlas's textures, their megabytes, the removed tiles not freed yet and the
    number of the last frame committed.

- **Lists keep their heights and scroll anchor** (2026-12-15, release 0.8.0-beta.8,
  `crates/flux-app/src/plugin_conversation.rs`): a FluxGram conversation with many photos and videos
  jumped while it scrolled. `src/elements/list.rs`:
  - `ListState::invalidate(range)` marks items for a new layout while their measured heights stay
    in the sum tree until the next paint (`ListItem::Measured { stale }`); `splice` threw the
    heights away and the scroll position moved by the items' height.
  - The wheel handler reads `last_painted_scroll_top`, which `splice` shifts by the items added or
    removed above it, and `scroll_base_version` resets the delta it has accumulated: a wheel event
    between a `splice` (older messages loaded) and the next paint no longer jumps by a page.
  - A bottom-aligned list pins to the bottom only once its last item is measured: a fast scroll
    down no longer skips the items below the measured overdraw.
  - Tests: `list::test` (`cargo test --lib --features test-support,runtime_shaders list::` from
    `vendor/gpui`).
- **Path textures cover the paths** (2026-12-17, release 0.9.0 — memory,
  `src/platform/mac/metal_renderer.rs`, `src/platform/mac/shaders.metal`): paths are rasterized with
  4× MSAA into a texture, resolved into another and copied into the frame. gpui 0.2.2 kept both the
  size of the window for as long as it lived — for a 1800×1130 window at 2× ~130 MB of MSAA and
  ~33 MB more, the largest part of Flux's memory with two windows open — while Flux's paths (an
  agent composer's context ring, the git gutter's wedges, the git graph, the diff's and the merge
  view's connectors, the edges of an Automations canvas) cover a small part of it.
  - `PathAtlas` covers the region of a batch of paths (`paths_region`: their clipped bounds, in
    whole device pixels, inside the frame) and is made when a batch needs it, not when the window
    resizes: it grows to fit a larger batch in steps of 256 pixels (and keeps fitting what it fit:
    wide and tall batches in turns don't remake it), at most the frame, and shrinks to a batch
    once none has used more than half of it for 10 s (`path_atlas_resize`).
  - The shaders get the atlas's origin and size: the rasterization subtracts the origin from the
    vertices and adds it back for a gradient's position (`fill_color` lays gradients out in the
    frame); the sprite that copies a path into the frame samples the atlas at its position minus
    the origin. Whole-pixel origins keep the samples where they were: the editor and the git graph
    come out the same to the pixel, an Automations canvas differs in two edge pixels (float
    rounding of a sample on a curve's edge).
  - On Apple GPUs (`MTLGPUFamily::Apple7`, every Apple silicon Mac) the MSAA texture is
    memoryless: it lives in tile memory for the one pass that clears it and resolves it into the
    atlas, and takes no memory. The atlas is private (macOS's default for textures is managed: a
    copy in system memory on Intel).
  - Measured on a 1240×820 window at 2× with the git gutter's wedges drawn (debug build, the same
    scenario A/B three times): Metal's `currentAllocatedSize` 136.3 → 56.3 MB, the footprint 82–85 MB
    lower in each pair. A window that hasn't drawn a path yet didn't hold the textures' memory
    before either (Metal commits it on first use).
  - Windows' DirectX renderer still keeps window-sized path textures (its MSAA can't be
    memoryless): the same atlas there is in the 0.9.0 plan.
  - `FLUX_LOG=gpui::platform::mac::metal_renderer=debug`: a line for every atlas made, with its
    size, the batch's and the frame's. Tests: `path_atlas_tests` (`cargo test --lib --features
    test-support,runtime_shaders path_atlas` from `vendor/gpui`).
- **Title bar double click** (2026-12-17, macOS 27, `src/platform/mac/window.rs`): since macOS 27
  the window frame's own click recognizers act on a double click in the system title bar strip
  (the top 32 pt) by the system setting — zoom, fill, minimize or nothing — even over gpui's view,
  which still gets both clicks. AppKit acts on the second release, then hands it to the view, at
  the position it had in the old frame. Where that position still fell on Flux's title bar (40 pt
  tall), `titlebar_double_click` zoomed the window a second time: a window filling the screen,
  double-clicked 20–32 pt below its top, jerked 20 pt smaller and back.
  - Every mouse press records whether it was in the strip (`mouse_down_in_titlebar_strip`, by
    `in_titlebar_strip`: above the window's `contentLayoutRect`), before AppKit can resize the
    window. `titlebar_double_click` does nothing on macOS 27 and later when the press was there
    (`appkit_handles_titlebar_double_click`). Below the strip and on older macOS gpui acts as
    before; the system's «Fill» in the strip is now the real one (gpui used `zoom:` for it).
  - Found with a probe app (`playground/titlebar-double-click` in the flux-dev folder): the stack is
    `NSWindow sendEvent:` → the frame's gesture recognizers →
    `-[NSTitledFrame _handlePossibleDoubleClickWithModifiers:]` → the zoom button → `zoom:`. Checked
    in Flux itself with the same folder's `inject.m` (a double click posted into a scratch Flux,
    every `zoom:` counted with its caller).
- **Text drawn at its final width** (2026-12-17, release 0.9.0, `crates/flux-app/src/claude_cards.rs`):
  Claude's question card with a long question drew its options a letter wide, in a tall narrow
  column over the composer. A text paints the lines of its last measurement, and taffy measures a
  text several times in one layout: a block container lays its children out while measuring itself,
  at the width of their content, and a cached result skips the later calls at the final width. The
  lines painted were shaped for a narrower width than the text's bounds.
  - `src/elements/text.rs`: `TextSource` keeps what shaping needs (the text and its runs, the font,
    its size and line height, whether it wraps, the line clamp and the truncation suffix), made once
    per `layout`. `TextLayout::prepaint` shapes the lines again at the final width when the measured
    ones don't fit it or were wrapped or truncated for a narrower one; lines shaped for the final
    width, the usual case, stay.
  - In Flux the card's rows and an option's description are flex columns
    (`claude_cards.rs`): measured as blocks, they kept the width of their content.
  - Tests: `text::tests` (`cargo test --lib --features test-support,runtime_shaders text::tests`
    from `vendor/gpui`).

- **Graphics memory per window** (2026-12-17, release 0.9.0 — memory report part B,
  `crates/flux-app/src/memory_report.rs`): Flux's memory report shows what each window's renderer
  holds in the GPU's memory, so that a tester's report says which buffers grew.
  - `src/platform.rs`: `GraphicsMemory` (the window's textures and buffers, those every window
    shares, the frames presented, what the device allocated in all), `GraphicsTexture` (purpose,
    size in device pixels, bytes) and `GraphicsPurpose` (frame, path atlas and its multisampled
    copy, monochrome and polychrome atlas, instance buffer); `PlatformWindow::graphics_memory`
    (default `None`) and `Window::graphics_memory`.
  - macOS (`metal_renderer.rs`, `metal_atlas.rs`): the layer's drawables are counted as the
    renderer draws into them — told apart by their texture (the layer reuses them), up to
    `maximumDrawableCount`, forgotten on resize —; the path atlas, the sprite atlas's textures and
    the drawables report Metal's `allocatedSize` (a memoryless multisampled texture counts 0); the
    instance buffer pool, shared by the windows, counts the bytes of its buffers alive
    (`live_bytes`: kept and in frames; a buffer of a failed frame goes back to the pool so it is
    counted); `device_allocated` is `MTLDevice.currentAllocatedSize`.
  - Windows (`directx_renderer.rs`, `directx_atlas.rs`): the swap chain's buffers, the two
    window-sized path textures, the atlas's textures (by their allocator's size and format) and
    each pipeline's instance buffer, by size and format; Direct3D 11 doesn't tell the device's
    total (Flux reads the process's video memory from DXGI itself).
  - Checked against `vmmap -w` on a 1240×821 window at 2×: the three drawables 47.5 MB = the three
    `CAMetalLayer Display Drawable` IOSurfaces; atlases and instance buffers 7.0 of the 8.1 MB of
    `IOAccelerator (graphics)` (the rest is Metal's own); a 256×512 path atlas 0.5 MB, in the
    owned unmapped memory. While a window presents frame after frame (an animation, scrolling, a
    working agent's pulse) the GPU driver holds ~41 MB more of its own (twenty 2 MB blocks of
    owned unmapped graphics memory, outside `currentAllocatedSize`), and marks it purgeable ~2.5 s
    after the last frame — two drawables instead of three, an opaque layer or a command queue of
    four buffers don't change it.
  - Tests: `graphics_memory_tests` (`cargo test --lib --features test-support,runtime_shaders
    graphics_memory` from `vendor/gpui`).

- **Picture memory** (2026-12-18, release 0.9.0 — step «heap», `crates/flux-app/src/image_view.rs`,
  `image_memory.rs`): gpui's asset cache kept every picture it decoded for the life of the app, and
  a window's first picture atlas took a 1024² texture for a couple of icons.
  - `src/asset_cache.rs`: `Asset::IMAGE` (default `false`) and `Asset::render_image` (default
    `None`), set by `img`'s loaders (`src/elements/img.rs`: `ImageAssetLoader`, `ImageDecoder`;
    `AssetLogger` passes them on). `App::fetch_asset` (`src/app.rs`) notes when an image asset was
    last fetched; a sweep every 10 s (a task that runs only while image assets are held) removes
    from `loading_assets` those that no window drew in its last frame and nothing fetched for
    `IMAGE_ASSET_IDLE` (30 s), and drops their tiles from every window's sprite atlas
    (`App::drop_image`). A picture loading stays; a failed one is tried again when drawn again;
    `remove_asset` forgets the use too. While a window is out for an update nothing goes.
  - What a window draws: `Window::use_asset` / `get_asset` note an image asset in
    `Window::image_assets_drawn`; `draw` turns the list into `image_assets_on_screen` once the frame
    is done. A cached view (`src/view.rs`, `AnyViewState::image_assets`) keeps the pictures it drew
    and notes them again when it replays its last frame, so a picture on screen is never let go.
  - `App::image_asset_memory()` → `ImageAssetMemory { images, bytes }` (the frames' pixels):
    Flux's memory report line «Interface pictures». `App::entity_drawn(entity)`: whether a window
    drew a view in its last frame (`DispatchTree::contains_view`, `src/key_dispatch.rs`: the views
    of the rendered frame, cached ones too — not `window_invalidators_by_entity`, which also holds
    every entity the frame read, e.g. each tab's title) — the picture viewer lets its pictures go
    out of sight.
  - Atlas (`src/platform/mac/metal_atlas.rs`, `src/platform/windows/directx_atlas.rs`,
    `push_texture`): a polychrome (picture, 4 bytes a pixel) texture starts at 512² (1 MB) instead
    of 1024² (4 MB); a monochrome one (glyphs) stays 1024²; a larger picture still gets a texture
    of its size, up to 16384².
  - `ImageCache` providers (`image_cache`, `RetainAllImageCache`) are left as they are: Flux uses
    none.
  - Tests: `asset_cache::image_asset_tests` (`cargo test --lib --features
    test-support,runtime_shaders image_asset` from `vendor/gpui`).
- **Spare drawables** (2026-12-18, release 0.9.0 — memory, `src/platform/mac/metal_renderer.rs`,
  `src/platform/mac/window.rs`): a window's `CAMetalLayer` keeps up to 3 drawables the size of the
  window — 33 MB each for a 1800×1130 window at 2×, ~98 MB — for as long as it lives, however
  rarely it draws.
  - `MetalRenderer::release_spare_drawables` lets go of all but the drawable on screen (the window
    server holds that one, and the window goes on showing it): it changes `drawableSize` to 1×1 and
    straight back, which makes the layer drop its free drawables at once; a smaller
    `maximumDrawableCount` doesn't (measured: `perf/memory-2026-12-17/drawables-2026-12-18`,
    `pool-test.swift`, `window-test.swift`). The next frame makes a drawable of the same size.
  - `release_idle_drawables`, on every tick of the display link (`step`): after 10 s without a
    frame the window keeps one drawable; with frames only now and then — none closer than 100 ms
    to the one before, like a blinking cursor's — two. A hidden window (minimized, on another
    desktop, covered: `windowDidChangeOcclusionState`) lets its spare ones go as it hides.
  - Flux's memory report counts the drawables the renderer drew into: the released ones leave the
    list. `FLUX_LOG=gpui::platform::mac::metal_renderer=debug`: a line for each release.
  - Instead of 2 drawables for good (≈ −33 MB, but a frame waits for the one on screen at 120 Hz,
    and `nextDrawable` waits without a timeout).
- **Shader check** (2026-12-18, release 0.9.0, `src/platform/windows/directx_renderer.rs`,
  `src/platform/windows.rs`, `src/platform.rs`): with `runtime_shaders` Flux compiles the Windows
  shaders as it starts, and nothing built them before — a mistake in the HLSL would leave a user's
  windows without frames. `gpui::compile_all_shaders()` (Windows, `runtime_shaders`) compiles every
  shader of the renderer and the emoji rasterizer as at run time; Flux's Windows CI calls it in the
  test `the_windows_shaders_compile` (`crates/flux-app/src/main.rs`). It guards the path atlas for
  Windows («Path textures cover the paths»), which is written there blind.
- **The app's own appearance** (2026-12-23, release 0.10.0, `src/window.rs`): Flux sets the
  appearance of the app (light or dark) with its theme, while the app is being updated, and AppKit
  tells every window at once. The window's update failed then ("RefCell already borrowed" in the
  log) and it kept the old appearance; it hears of the change right after now.
- **Decorations of aligned text** (2026-12-24, release 0.10.0, `src/text_system/line.rs`): in centered
  or right-aligned text a background, an underline or a strikethrough that ran up to the end ended
  where the text of a left-aligned line would, and after a wrap it began at the block's left edge
  (seen as search matches beside the words in a table's aligned columns). Both ends now come from
  `aligned_origin_x`, like the glyphs.
- **Focused bounds** (2026-12-24, release 0.10.0, `crates/flux-base/src/ui/params/implementations/keys.rs`):
  `Window::focused_bounds()` tells where the focused element was drawn, also out of sight: Tab in the
  settings leads to a control below the page's edge, and the page scrolls to it.
- **No-break spaces** (2026-12-24, release 0.10.0, `src/text_system/line_wrapper.rs`): the wrapper
  took U+00A0, U+2007, U+202F and U+2060 for places to break a line at. They are parts of a word
  now, so “14 px” joined by one stays together, and the padding inside a pill of the Markdown
  preview (`crates/flux-editor/src/model/markdown_preview/implementations/pills.rs`) never leaves
  the words it surrounds.
- **Quick clicks on links** (2026-12-24, release 0.10.0, `src/elements/text.rs`): `InteractiveText`
  started to listen for the release of the button only in the frame after the press. A tap on a
  trackpad can press and release within one frame: the click was lost, and the next one counted from
  the lost one's place. It listens for both at once now; a release outside the text forgets the press.
- **Texts of several lines** (2026-12-25, release 0.10.0, `src/elements/text.rs`): `line_clamp` with
  `text_ellipsis` cut the text to the clamp's lines times the width, counted without the breaks
  between words: the last line went on past the edge without its “…”. The text is cut now where the
  last line in sight ends — whole words, then “…” — as `line-clamp` of CSS (`TextSource::clamp`).
  Test: `a_text_of_several_lines_ends_with_the_suffix_on_the_last_one`.

## Moving to a newer gpui

1. Copy the new crate from `~/.cargo/registry/src/*/gpui-<version>/` (`src/`, `build.rs`,
   `resources/`, the licence, the README) and its `Cargo.toml` without `[[example]]`, `[[test]]`,
   `[[bench]]` and the dev-dependencies.
2. Apply `flux.patch` (`patch -p1 -d vendor/gpui < vendor/gpui/flux.patch`) and fix what doesn't
   apply by the descriptions above; grep the new `window.rs` for new `platform_window.` calls that
   take or give positions — they need the scale too.
3. Regenerate the patch from the crate's directory, `src/` and `build.rs`:
   `diff -ruN ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-<version>/src src > flux.patch`,
   then `diff -uN ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-<version>/build.rs build.rs >> flux.patch`
   (paths relative to `vendor/gpui`).
4. Check by hand: the mouse, scrolling, file drops and the input method (Japanese, Pinyin) at 125 %,
   the traffic lights at 80 % and 125 %; Quit in the Dock with an unsaved document (the question,
   Cancel keeps Flux, Don't Save quits); a swipe down over a plugin board in a narrow tab scrolls a
   lane and doesn't slide the board, a sideways swipe slides it; along a toolbar the next button's
   tooltip shows at once, a tooltip fades out when the mouse leaves, and after a click it waits.
   On Windows: signing out with a project open, then starting Flux, brings the project back with its
   tabs; the window resizes from its top edge and moves by its title bar. Files: Copy in Finder or
   Explorer, Paste in the project tree copies them in; Copy in the tree, Paste in Finder or
   Explorer copies the file there (Cut in the tree, Paste in Explorer moves it); text copied in
   Flux still pastes as text elsewhere. A pinch over a picture, in its tab and in the popup, at
   100 % and 125 %, zooms around the fingers (on Windows with a precision touchpad too). In a
   FluxGram chat a round video message plays as a circle with smooth edges and a video's corners
   are rounded, at 100 % and 125 %. On macOS 27, a double click on the title bar — near its top
   and at its bottom edge — zooms the window once, from a screen-filling and from a smaller
   window (and fills, minimizes or does nothing by the system setting). A chat with animated
   stickers playing for minutes: the stickers, avatars and pictures stay right, nothing flickers,
   and Flux's memory in Activity
   Monitor stays flat. Paths look as before: the git gutter's wedges, the git graph, the diff's
   connectors, an agent composer's context ring and an Automations canvas's edges with their
   gradients, also after resizing the window and scrolling them to its edges. Claude's question
   card with a long question that wraps shows its options across the card, with labels and
   descriptions readable. A quick tap on a link in a chat and in the Markdown preview opens it.
